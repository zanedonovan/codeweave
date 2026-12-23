//! Test transport: bounded length-prefixed UTF-8 frames, suitable for thousands
//! of synchronous source-API calls in one Vitest worker.
use std::io::{self, Read, Write};
pub fn serve(mut mask: impl FnMut(&str, &str) -> Option<String>) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut hdr = [0; 5];
        if input.read(&mut hdr[..1])? == 0 {
            break;
        }
        input.read_exact(&mut hdr[1..])?;
        let n = u32::from_be_bytes(hdr[1..].try_into().unwrap()) as usize;
        if hdr[0] == 0 || hdr[0] > 32 || n > 4 * 1024 * 1024 {
            return Err(io::Error::other("invalid mask frame length"));
        }
        let mut pair = vec![0; usize::from(hdr[0]) + n];
        input.read_exact(&mut pair)?;
        let (lang, src) = pair.split_at(usize::from(hdr[0]));
        let text = |e| io::Error::new(io::ErrorKind::InvalidData, e);
        let result = mask(
            std::str::from_utf8(lang).map_err(text)?,
            std::str::from_utf8(src).map_err(text)?,
        );
        output.write_all(&[u8::from(result.is_none())])?;
        let data = result.as_deref().unwrap_or("").as_bytes();
        output.write_all(&(data.len() as u32).to_be_bytes())?;
        output.write_all(data)?;
        output.flush()?;
    }
    Ok(())
}
