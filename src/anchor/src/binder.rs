//! Calls Meta's TrackingEnvironment service through Android's `service` binary and decodes the
//! parcel replies (little-endian words) it prints.
use super::*;

/// Runs `service call TrackingEnvironment <op> [i32 ...]` in a mount namespace where the
/// headset's Android property area is visible, with a time limit so a wedged service cannot
/// block the daemon.
const SERVICE: &str = r#"mount --bind /run/q1track/__properties__ /dev/__properties__ 2>/dev/null; exec env ANDROID_ROOT=/system ANDROID_DATA=/data ANDROID_RUNTIME_ROOT=/apex/com.android.runtime /system/bin/service "$@""#;

fn words(text: &str) -> Vec<u32> {
    text.lines()
        .filter_map(|s| {
            let line = s.trim_start();
            if line.starts_with("0x") {
                line.split_once(": ").map(|v| v.1)
            } else {
                line.split_once("Parcel(").map(|v| v.1)
            }
        })
        .flat_map(|s| {
            s.split_whitespace()
                .take_while(|w| w.len() == 8 && w.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(|w| u32::from_str_radix(w, 16).unwrap())
        })
        .collect()
}
fn call(op: &str, args: &[u32]) -> io::Result<Vec<u32>> {
    let mut cmd = Command::new("timeout");
    cmd.args([
        "-k",
        "1",
        "20",
        "unshare",
        "-m",
        "sh",
        "-c",
        SERVICE,
        "svc",
        "call",
        "TrackingEnvironment",
        op,
    ]);
    for a in args {
        cmd.arg("i32").arg((*a as i32).to_string());
    }
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(io::Error::other("tracking service unavailable"));
    }
    Ok(words(&String::from_utf8_lossy(&out.stdout)))
}
/// Decodes a parcel string16: `[status, length, utf16 words...]`.
fn string16(w: &[u32]) -> String {
    let [0, n, body @ ..] = w else {
        return String::new();
    };
    if !(1..=64).contains(n) || body.len() * 2 < *n as usize {
        return String::new();
    }
    let data: Vec<u16> = body
        .iter()
        .flat_map(|v| [*v as u16, (*v >> 16) as u16])
        .take(*n as usize)
        .collect();
    String::from_utf16(&data).unwrap_or_default()
}
pub fn current() -> io::Result<String> {
    let s = string16(&call("4", &[])?);
    // The all-zero UUID means no map is loaded.
    Ok(if s.starts_with("00000000-0000") {
        String::new()
    } else {
        s
    })
}
pub fn clear() -> io::Result<()> {
    if call("6", &[])?.first() != Some(&0) {
        return Err(io::Error::other("map clear failed"));
    }
    Ok(())
}
pub fn place() -> io::Result<[u32; 2]> {
    match call("10", &[])?.as_slice() {
        [0, 1, a, b, ..] => Ok([*a, *b]),
        _ => Err(io::Error::other("anchor placement failed")),
    }
}
/// Decodes the 16-byte UUID in a persist reply as `8-4-4-4-12` hex.
fn uuid(w: &[u32]) -> Option<String> {
    let [0, 1, body @ ..] = w else { return None };
    let h: String = body
        .get(..4)?
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .map(|b| format!("{b:02x}"))
        .collect();
    if h.starts_with("000000000000") {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    ))
}
pub fn persist([a, b]: [u32; 2]) -> io::Result<String> {
    uuid(&call("13", &[1, a, b])?).ok_or_else(|| io::Error::other("anchor persistence failed"))
}
#[test]
fn parcels() {
    assert_eq!(
        string16(&words(
            "Result: Parcel(00000000 00000003 00620061 00000063   '..')"
        )),
        "abc"
    );
    assert!(string16(&[0, 5, 1]).is_empty());
    assert!(uuid(&[0, 1, 0, 0, 0, 0]).is_none());
    let value =
        words("0x00000000: 00000000 00000001 04030201 08070605\n0x00000010: 0c0b0a09 100f0e0d");
    assert_eq!(
        uuid(&value).unwrap().replace('-', ""),
        (1..=16).map(|n| format!("{n:02x}")).collect::<String>()
    );
}
