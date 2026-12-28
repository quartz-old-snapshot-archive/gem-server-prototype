//! Shared blocking transfer. Keep at most one unacknowledged chunk in tide.
pub trait Peer {
    type Error;
    fn send(&mut self, data: &[u8]) -> Result<(), Self::Error>;
    fn receive(&mut self, data: &mut [u8]) -> Result<(), Self::Error>;
}

pub fn transfer<P: Peer>(
    peer: &mut P,
    length: u32,
    mut read: impl FnMut(&mut [u8]) -> Result<(), P::Error>,
    bad_ack: impl FnOnce() -> P::Error,
) -> Result<(), P::Error> {
    peer.send(&length.to_le_bytes())?;
    let mut buf = [0; 1024];
    let mut left = length as usize;
    while left > 0 {
        let n = left.min(buf.len());
        read(&mut buf[..n])?;
        peer.send(&buf[..n])?;
        let mut ack = [0];
        peer.receive(&mut ack)?;
        if ack != [1] {
            return Err(bad_ack());
        }
        left -= n;
    }
    Ok(())
}
