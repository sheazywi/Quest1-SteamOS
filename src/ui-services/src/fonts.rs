//! Request the same four faces the running Steam client uses. Pipe them straight
//! to Orbit, one face at a time. No file cache, extra browser or page navigation.
use super::{Page, Result, targets};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::io::{self, IsTerminal, Write};

const FACES: [&str; 4] = ["Regular", "Medium", "Bold", "RegularItalic"];
const REQUEST: &str = r#"
(async () => {
    if (location.origin !== 'https://steamloopback.host') return null;
    const r = await fetch('/custom_fonts/clientui.uifont?MotivaSans-FACE');
    if (!r.ok) return null;
    const blob = await r.blob();
    if (blob.size > 524288) return null;
    const reader = new FileReader();
    return new Promise(resolve => {
        reader.onload = () => resolve(reader.result.split(',')[1]);
        reader.onerror = () => resolve(null);
        reader.readAsDataURL(blob);
    });
})()
"#;

pub fn run() -> Result<()> {
    let mut out = io::stdout().lock();
    if out.is_terminal() {
        return Err("fonts requires a binary pipe".into());
    }
    let pages = targets()?;
    let shared = pages.iter().find(|p| p["title"] == "SharedJSContext").ok_or("Steam unavailable")?;
    let mut page = Page::new(shared)?;
    for face in FACES {
        let value = page.evaluate(&REQUEST.replace("FACE", face), true)?;
        let bytes = STANDARD.decode(value.as_str().ok_or("Steam font unavailable")?)?;
        if bytes.len() > 512 * 1024 || !bytes.starts_with(b"\0\x01\0\0") {
            return Err("invalid Steam font".into());
        }
        out.write_all(&(bytes.len() as u32).to_le_bytes())?;
        out.write_all(&bytes)?;
    }
    Ok(())
}
