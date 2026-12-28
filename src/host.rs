//! Portable server for an operator-controlled directory of application gems.
mod protocol;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

type Catalog = BTreeMap<[u8; 32], File>;

impl protocol::Peer for TcpStream {
    type Error = io::Error;
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.write_all(bytes)
    }
    fn receive(&mut self, bytes: &mut [u8]) -> io::Result<()> {
        self.read_exact(bytes)
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

// Pin open files at startup. No path is constructed from client input.
fn catalog(dir: &Path) -> io::Result<Catalog> {
    let mut files = Catalog::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let filename = entry.file_name();
        let Some(name) = filename.to_str().and_then(|n| n.strip_suffix(".gem")) else {
            continue;
        };
        if name.len() > 27
            || !name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            || !name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return Err(invalid("invalid gem filename"));
        }
        if matches!(
            name,
            "gem-server"
                | "gem-fetch"
                | "files"
                | "terminal"
                | "slate"
                | "tasks"
                | "task-manager"
                | "settings"
                | "text-editor"
        ) {
            return Err(invalid("factory applications cannot be hosted"));
        }
        let file = File::open(entry.path())?;
        if !(1..=112 * 1024 * 1024).contains(&file.metadata()?.len()) {
            return Err(invalid("invalid gem length"));
        }
        let prefix = format!("(gem {name} ");
        let mut header = [0; 33];
        (&file).read_exact(&mut header[..prefix.len()])?;
        if !header.starts_with(prefix.as_bytes()) {
            return Err(invalid("manifest does not match filename"));
        }
        let mut key = [0; 32];
        key[..name.len()].copy_from_slice(name.as_bytes());
        key[name.len()..name.len() + 4].copy_from_slice(b".gem");
        files.insert(key, file);
    }
    if files.is_empty() {
        return Err(invalid("no gems in repository directory"));
    }
    Ok(files)
}

fn serve(files: &mut Catalog, mut stream: TcpStream) -> io::Result<()> {
    use std::io::Seek;
    let timeout = Some(Duration::from_secs(10));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    stream.set_nodelay(true)?;
    let mut key = [0; 32];
    stream.read_exact(&mut key)?;
    let Some(file) = files.get_mut(&key) else {
        return stream.write_all(&[0; 4]);
    };
    file.rewind()?;
    let len = file.metadata()?.len();
    if !(1..=112 * 1024 * 1024).contains(&len) {
        return Err(invalid("invalid gem length"));
    }
    protocol::transfer(
        &mut stream,
        len as u32,
        |part| file.read_exact(part),
        || invalid("invalid acknowledgement"),
    )
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let usage = || invalid("usage: gem-server DIRECTORY [IP:PORT]");
    let dir = args.next().ok_or_else(usage)?;
    let bind = args.next().unwrap_or_else(|| "127.0.0.1:7042".into());
    if args.next().is_some() {
        return Err(usage());
    }
    let mut files = catalog(Path::new(&dir))?;
    let listener = TcpListener::bind(bind.to_str().ok_or_else(usage)?)?;
    println!("Serving {} gems on {}", files.len(), listener.local_addr()?);
    for stream in listener.incoming() {
        if let Err(err) = serve(&mut files, stream?) {
            eprintln!("transfer failed: {err}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_transfer() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("gem-server-test-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let mut bytes = vec![42; 2049];
        bytes[..11].copy_from_slice(b"(gem demo 3");
        fs::write(dir.join("demo.gem"), &bytes)?;
        let mut files = catalog(&dir)?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let worker = std::thread::spawn(move || {
            for i in 0..3 {
                let result = serve(&mut files, listener.accept().unwrap().0);
                assert_eq!(result.is_ok(), i != 1);
            }
        });
        for i in 0..3 {
            let mut peer = TcpStream::connect(address)?;
            let mut key = [0; 32];
            key[..8].copy_from_slice(if i == 0 { b"../x.gem" } else { b"demo.gem" });
            peer.write_all(&key)?;
            let mut length = [0; 4];
            peer.read_exact(&mut length)?;
            if i == 0 {
                assert_eq!(length, [0; 4]);
                continue;
            }
            assert_eq!(u32::from_le_bytes(length), 2049);
            for part in bytes.chunks(1024) {
                let mut received = vec![0; part.len()];
                peer.read_exact(&mut received)?;
                assert_eq!(part, received);
                peer.write_all(&[if i == 1 { 0 } else { 1 }])?;
                if i == 1 {
                    break;
                }
            }
        }
        worker.join().unwrap();
        fs::remove_file(dir.join("demo.gem"))?;
        fs::remove_dir(dir)
    }
}
