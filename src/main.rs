#![no_std]
#![no_main]

use quartz::{App, Result, network::TcpStream, status};

mod protocol;
quartz::entry!(main);

impl protocol::Peer for TcpStream<'_> {
    type Error = u32;
    fn send(&mut self, data: &[u8]) -> Result<()> {
        self.write_all(data)
    }
    fn receive(&mut self, data: &mut [u8]) -> Result<()> {
        self.read_exact(data)
    }
}

/// A request selects an entry in the granted document, never a filesystem path.
fn serve(app: &App, peer: &mut TcpStream<'_>) -> Result<()> {
    let mut request = [0; 32];
    peer.read_exact(&mut request)?;
    let input = app.input()?;
    let mut offset = 0;
    let mut header = [0; 36];
    loop {
        let mut used = 0;
        while used < header.len() {
            let n = input.read_at(offset, &mut header[used..])?;
            if n == 0 {
                return peer.write_all(&[0; 4]);
            }
            used += n;
            offset += n as u64;
        }
        let left = u32::from_le_bytes(header[32..].try_into().unwrap()) as usize;
        if left == 0 || left > quartz_gem::bundle::LIMIT {
            return Err(status::INVALID_ARGUMENT);
        }
        if header[..32] != request {
            offset += left as u64;
            continue;
        }
        return protocol::transfer(
            peer,
            left as u32,
            |buf| {
                let mut used = 0;
                while used < buf.len() {
                    let n = input.read_at(offset, &mut buf[used..])?;
                    if n == 0 {
                        return Err(status::IO_ERROR);
                    }
                    offset += n as u64;
                    used += n;
                }
                Ok(())
            },
            || status::IO_ERROR,
        );
    }
}

fn main(app: App) -> Result<i32> {
    let term = app.terminal()?;
    term.write(b"gem-server ready on port 7042\n")?;
    loop {
        let mut peer = match app.accept(7042) {
            Err(status::TIMED_OUT) => continue,
            result => result?,
        };
        let ok = serve(&app, &mut peer).is_ok();
        let _ = peer.close();
        term.write(if ok {
            b"request complete\n"
        } else {
            b"transfer failed\n"
        })?;
    }
}
