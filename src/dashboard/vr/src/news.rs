//! Steam news posts for the dashboard's news feed, read from the installed client's local
//! `librarycache` JSON files.
use serde_json::Value;
use std::{fs, io::Read};

/// News summary and title lengths kept per post.
const MAX_SUMMARY_CHARS: usize = 500;
const MAX_TITLE_CHARS: usize = 128;
/// Limits while scanning the library cache: files examined, file size, posts collected.
const MAX_CACHE_FILES: usize = 128;
const MAX_CACHE_FILE_BYTES: u64 = 524_288;
const MAX_COLLECTED_POSTS: usize = 256;
/// Posts kept after de-duplication and sorting.
const MAX_POSTS: usize = 64;

/// One news or event post from the Steam library cache.
#[derive(PartialEq, Clone)]
pub struct Post {
    pub id: u32,
    pub gid: u64,
    pub title: String,
    pub summary: String,
    pub time: u64,
}

impl Post {
    /// Older local caches have titles and summaries but no event type.
    pub fn heading(&self) -> (&'static str, u32) {
        let text = self.title.to_ascii_lowercase();
        if text.contains("event") {
            ("IN-GAME EVENT", 0xe1eab8)
        } else if text.contains("update") || text.contains("patch") || text.contains("hotfix") {
            ("REGULAR UPDATE", 0x8bc7ef)
        } else {
            ("NEWS", 0xdcdedf)
        }
    }
}

/// Parses the Steam `librarycache` JSON shape (`[["feed", {"data": [{"details": ...}]}]]`)
/// and appends valid posts to `out`.
fn parse(bytes: &[u8], out: &mut Vec<Post>) {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return;
    };
    for pair in value.as_array().into_iter().flatten() {
        for item in pair[1]["data"].as_array().into_iter().flatten() {
            let d = &item["details"];
            let number = |key: &str| {
                d[key]
                    .as_u64()
                    .or_else(|| d[key].as_str()?.parse().ok())
                    .unwrap_or_default()
            };
            let Ok(id) = u32::try_from(number("appid")) else {
                continue;
            };
            let gid = number("gid");
            if let Some(s) = d["strTitle"].as_str()
                && id > 0
                && gid > 0
                && !s.is_empty()
            {
                out.push(Post {
                    id,
                    gid,
                    summary: d["strSummary"]
                        .as_str()
                        .unwrap_or_default()
                        .chars()
                        .take(MAX_SUMMARY_CHARS)
                        .collect(),
                    title: s.chars().take(MAX_TITLE_CHARS).collect(),
                    time: number("rtPostTime"),
                });
            }
        }
    }
}

/// Loads the newest news posts from the single Steam user's library cache, newest first and
/// de-duplicated by global id.
pub fn load() -> Vec<Post> {
    // Only one user's cache is trusted: with several accounts there is no way to tell which
    // one is signed in.
    let mut dirs = fs::read_dir(crate::library::root().join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|d| d.path().join("config/localconfig.vdf").is_file());
    let Some(dir) = dirs.next() else {
        return vec![];
    };
    if dirs.next().is_some() {
        return vec![];
    }
    let mut out = vec![];
    for f in fs::read_dir(dir.path().join("config/librarycache"))
        .into_iter()
        .flatten()
        .flatten()
        .take(MAX_CACHE_FILES)
    {
        if f.path().extension().is_some_and(|s| s == "json")
            && f.metadata()
                .is_ok_and(|m| m.is_file() && m.len() < MAX_CACHE_FILE_BYTES)
            && let Ok(file) = fs::File::open(f.path())
        {
            let mut buf = Vec::new();
            if file
                .take(MAX_CACHE_FILE_BYTES)
                .read_to_end(&mut buf)
                .is_ok()
            {
                parse(&buf, &mut out)
            }
            if out.len() >= MAX_COLLECTED_POSTS {
                break;
            }
        }
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.time));
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.gid));
    out.truncate(MAX_POSTS);
    out
}

#[test]
fn news() {
    let mut list = vec![];
    parse(br#"[["feed",{"data":[{"details":{"strTitle":"Patch","gid":"765","appid":10,"rtPostTime":89}},{"details":{"strTitle":"Bad","gid":"abc","appid":1}}]}]]"#,&mut list);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].gid, 765)
}
