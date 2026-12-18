//! Host filter. Takes one raw Linux Image on stdin and writes a raw Image on
//! stdout. The normal boot builder owns compression, appended DTBs and signing.
#![forbid(unsafe_code)]

use q1boot::{MAX_RUNTIME, PREFIX};
use std::io::{self, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("usage: q1pack q1boot.bin < Image > wrapped")?;
    let mut loader = Vec::new();
    std::fs::File::open(path)?
        .take(PREFIX)
        .read_to_end(&mut loader)?;
    let mut image = Vec::new();
    io::stdin()
        .lock()
        .take(MAX_RUNTIME + 1)
        .read_to_end(&mut image)?;
    q1boot::prepare(&mut loader, &image)?;
    loader.resize(PREFIX as usize, 0);
    let mut out = io::stdout().lock();
    out.write_all(&loader)?;
    out.write_all(&image)?;
    out.flush()?;
    Ok(())
}
