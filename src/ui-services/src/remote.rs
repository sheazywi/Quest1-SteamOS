//! Remote login (SSH) for the toggle in the quick menu tab (device/q1-remote, 2026-12-17). `get` needs no privilege; the
//! change goes through `sudo -n q1-remote set on|off`, the only new root command (device/holo-qam.sh's sudoers line).
use serde_json::{json, Value};
use std::process::Command;

const REMOTE: &str = "/usr/local/sbin/q1-remote";

/// `ssh=on wifi=192.168.2.5` as `{"on":true,"wifi":"192.168.2.5"}`.
fn parse(out: &str) -> Value {
    // Looks up a `key=value` token among whitespace-separated words.
    let field = |key: &str| {
        out.split_whitespace()
            .find_map(|part| part.strip_prefix(key)?.strip_prefix('='))
    };
    json!({"on": field("ssh") == Some("on"), "wifi": field("wifi").unwrap_or("-")})
}

/// Reads the current remote-login state; `err: 1` when `q1-remote get` fails.
pub fn state() -> Value {
    Command::new(REMOTE)
        .arg("get")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| parse(&String::from_utf8_lossy(&output.stdout)))
        .unwrap_or_else(|| json!({"on":false,"wifi":"-","err":1}))
}

/// Turns remote login on or off via the sudoers-allowed `q1-remote set` command.
pub fn set(on: bool) -> bool {
    Command::new("/usr/bin/timeout")
        .args([
            "-k",
            "1",
            "15",
            "sudo",
            "-n",
            REMOTE,
            "set",
            if on { "on" } else { "off" },
        ])
        .output()
        .is_ok_and(|output| output.status.success())
}

#[test]
fn reads_what_q1_remote_prints() {
    assert_eq!(
        parse("ssh=on wifi=192.168.2.5\n"),
        json!({"on":true,"wifi":"192.168.2.5"})
    );
    assert_eq!(parse("ssh=off wifi=-\n"), json!({"on":false,"wifi":"-"}));
    assert_eq!(parse(""), json!({"on":false,"wifi":"-"}));
}
