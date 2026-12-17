//! Steam library data for the dashboard: installed games, the full catalog and collections
//! (from `q1-ui catalog`, with a local `localconfig.vdf` / `appinfo.vdf` fallback),
//! screenshots, artwork covers and the user's avatar.
use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

/// Longest game title kept from the binary appinfo cache.
const MAX_TITLE_CHARS: usize = 128;
/// Cap on `appinfo.vdf` bytes read per refresh.
const MAX_APPINFO_BYTES: u64 = 2 << 20;
/// Cap on the user's `localconfig.vdf` fallback file.
const MAX_LOCALCONFIG_BYTES: u64 = 4 << 20;

/// One game in the library: its ids, play history and capabilities.
#[derive(Default, Clone, PartialEq)]
pub struct Game {
    pub id: u32,
    pub title: String,
    /// Unix time of last play.
    pub last: u64,
    /// Total play time in minutes.
    pub minutes: u64,
    /// Play time in the last two weeks, in minutes.
    pub recent: u64,
    pub installed: bool,
    pub pc: bool,
    pub vr: bool,
    /// cannot be played on a flat screen
    pub vr_only: bool,
    pub favorite: bool,
    pub soundtrack: bool,
}

/// Parses `localconfig.vdf` for play history: apps with `LastPlayed`/`Playtime`/`Playtime2wks`.
fn history(text: &str) -> HashMap<u32, Game> {
    let mut out = HashMap::new();
    let mut depth = 0usize;
    let mut apps = None;
    let mut pending = "";
    let mut id = None;
    for line in text.lines() {
        match line.trim() {
            "{" => {
                depth += 1;
                if pending.eq_ignore_ascii_case("apps") {
                    apps = Some(depth)
                } else if apps == Some(depth - 1) {
                    id = pending.parse::<u32>().ok().filter(|i| *i != 0)
                }
                pending = "";
            }
            "}" => {
                if apps == Some(depth) {
                    apps = None
                }
                if apps == depth.checked_sub(1) {
                    id = None
                }
                depth = depth.saturating_sub(1);
            }
            _ => {
                let mut parts = line.split('"').skip(1).step_by(2);
                let Some(key) = parts.next() else { continue };
                pending = key;
                if let Some(id) = id
                    && apps == depth.checked_sub(1)
                    && let Some(value) = parts.next().and_then(|s| s.parse::<u64>().ok())
                {
                    let g = out.entry(id).or_insert_with(|| Game {
                        id,
                        ..Default::default()
                    });
                    if key.eq_ignore_ascii_case("lastplayed") {
                        g.last = value
                    }
                    if key.eq_ignore_ascii_case("playtime") {
                        g.minutes = value
                    }
                    if key.eq_ignore_ascii_case("playtime2wks") {
                        g.recent = value
                    }
                }
            }
        }
    }
    out.retain(|_, g| g.last > 0 || g.minutes > 0);
    out
}
/// Reads a little-endian u32 from the front of `b`, advancing it.
fn take32(b: &mut &[u8]) -> Option<u32> {
    let (a, r) = b.split_at_checked(4)?;
    *b = r;
    Some(u32::from_le_bytes(a.try_into().ok()?))
}

/// Walks a binary KeyValues record for the app's `common`/`name` string.
fn name(mut data: &[u8], keys: &[&[u8]]) -> Option<String> {
    let mut depth = 0usize;
    let mut common = false;
    while let Some((&kind, rest)) = data.split_first() {
        data = rest;
        if kind == 8 {
            depth = depth.checked_sub(1)?;
            if depth < 2 {
                common = false
            }
            continue;
        }
        let key = *keys.get(take32(&mut data)? as usize)?;
        match kind {
            0 => {
                depth += 1;
                if depth == 2 {
                    common = key == b"common"
                }
            }
            1 => {
                let n = data.iter().position(|&b| b == 0)?;
                if depth == 2 && common && key == b"name" && n > 0 {
                    return Some(
                        std::str::from_utf8(&data[..n])
                            .ok()?
                            .chars()
                            .take(MAX_TITLE_CHARS)
                            .collect(),
                    );
                }
                data = &data[n + 1..]
            }
            2 | 3 | 4 | 6 => data = data.get(4..)?,
            7 | 10 => data = data.get(8..)?,
            _ => return None,
        }
    }
    None
}
/// Fills in missing game titles from `appcache/appinfo.vdf` (binary KeyValues).
fn names(mut f: impl Read + Seek, games: &mut HashMap<u32, Game>) -> Option<()> {
    let mut h = [0; 16];
    f.read_exact(&mut h).ok()?;
    if h[..4] != [0x29, 0x44, 0x56, 7] {
        return None;
    }
    let end = u64::from_le_bytes(h[8..].try_into().ok()?);
    f.seek(SeekFrom::Start(end)).ok()?;
    let mut buf = vec![];
    (&mut f)
        .take(MAX_APPINFO_BYTES)
        .read_to_end(&mut buf)
        .ok()?;
    let mut b = &buf[..];
    let n = take32(&mut b)? as usize;
    if n > 65536 {
        return None;
    }
    let keys: Vec<_> = b.split(|&c| c == 0).take(n).collect();
    let mut pos = 16;
    let mut record = Vec::new();
    while pos + 8 <= end {
        f.seek(SeekFrom::Start(pos)).ok()?;
        f.read_exact(&mut h[..8]).ok()?;
        let mut header = &h[..8];
        let id = take32(&mut header)?;
        let size = take32(&mut header)? as usize;
        if id == 0 {
            break;
        }
        pos += 8 + size as u64;
        if pos > end {
            break;
        }
        if let Some(g) = games.get_mut(&id)
            && g.title.is_empty()
            && (60..=1024 * 1024).contains(&size)
        {
            record.resize(size, 0);
            f.read_exact(&mut record).ok()?;
            if let Some(title) = name(&record[60..], &keys) {
                g.title = title
            }
        }
    }
    Some(())
}
/// The Steam data directory (`~/.local/share/Steam`).
pub fn root() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join(".local/share/Steam")
}

/// Runs `q1-ui catalog` and parses the full library, collections, favorites and soundtracks.
fn remote() -> Option<(HashMap<u32, Game>, Sets)> {
    let data = std::process::Command::new("timeout")
        .env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .args(["-k", "1", "5", "/usr/local/bin/q1-ui", "catalog"])
        .output()
        .ok()?;
    if !data.status.success() {
        return None;
    }
    type Row = (u32, String, u64, u64, u64, bool, bool, bool);
    let mut all: serde_json::Value = serde_json::from_slice(&data.stdout).ok()?;
    let rows: Vec<Row> = serde_json::from_value(all["games"].take()).ok()?;
    let sets = serde_json::from_value(all["collections"].take()).unwrap_or_default();
    let mut ids = |key: &str| {
        serde_json::from_value::<std::collections::HashSet<u32>>(all[key].take())
            .unwrap_or_default()
    };
    let favorites = ids("favorites");
    let soundtracks = ids("soundtracks");
    Some((
        rows.into_iter()
            .map(|(id, title, last, minutes, recent, pc, vr, vr_only)| {
                (
                    id,
                    Game {
                        id,
                        title,
                        last,
                        minutes,
                        recent,
                        pc,
                        vr,
                        vr_only,
                        installed: false,
                        favorite: favorites.contains(&id),
                        soundtrack: soundtracks.contains(&id),
                    },
                )
            })
            .collect(),
        sets,
    ))
}
/// The user's collections of games: name, games.
pub type Sets = Vec<(String, Vec<u32>)>;
/// Loads the library: the catalog from `q1-ui` when available, otherwise from the local Steam
/// files; installed games from `installed` are merged in. Returns the sorted games and the
/// user's collections.
pub fn load(installed: &[(u32, String)]) -> (Vec<Game>, Sets) {
    let root = root();
    let live = remote();
    let fallback = live.is_none();
    let (mut games, sets) = live.unwrap_or_default();
    let mut files = fs::read_dir(root.join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("config/localconfig.vdf"))
        .filter(|p| p.is_file());
    // The local fallback only trusts a single Steam account.
    if fallback
        && let Some(path) = files.next()
        && files.next().is_none()
        && let Ok(file) = fs::File::open(path)
    {
        let mut text = String::new();
        if file
            .take(MAX_LOCALCONFIG_BYTES)
            .read_to_string(&mut text)
            .is_ok()
            && (text.len() as u64) < MAX_LOCALCONFIG_BYTES
        {
            games = history(&text)
        }
    }
    for (id, title) in installed {
        let g = games.entry(*id).or_default();
        g.id = *id;
        g.title = title.clone();
        g.installed = true
    }
    if fallback && let Ok(file) = fs::File::open(root.join("appcache/appinfo.vdf")) {
        names(file, &mut games);
    }
    let mut list: Vec<_> = games
        .into_values()
        .filter(|g| !g.title.is_empty())
        .collect();
    list.sort_by_key(|g| (g.soundtrack, std::cmp::Reverse(g.last), g.id));
    (list, sets)
}
/// Cache the index once on refresh. Sorting and lowercasing every title on
/// each pointer move was visible on large libraries.
pub fn alphabetical(catalog: &[Game]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..catalog.len()).collect();
    order.sort_by_cached_key(|&i| catalog[i].title.to_lowercase());
    order
}
/// All local screenshots as `(app id, file name, path)`, sorted.
pub fn screenshots() -> Vec<(u32, String, std::path::PathBuf)> {
    let mut out = vec![];
    for user in fs::read_dir(root().join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
    {
        for app in fs::read_dir(user.path().join("760/remote"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(id) = app.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            for file in fs::read_dir(app.path().join("screenshots"))
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = file.file_name().to_string_lossy().into_owned();
                if name.ends_with(".jpg") || name.ends_with(".png") {
                    out.push((id, name, file.path()))
                }
            }
        }
    }
    out.sort();
    out
}

/// Finds the best artwork cover for `id` in the cached art directory `root`, preferring the
/// aspect-ratio-appropriate key (`hero` for wide banners, `600x900` for portrait).
pub fn cover(root: &Path, id: u32, w: i32, h: i32) -> Option<std::path::PathBuf> {
    let path = root.join(id.to_string());
    let mut dirs = vec![path.clone()];
    dirs.extend(
        fs::read_dir(path)
            .ok()?
            .flatten()
            .filter(|d| d.file_type().is_ok_and(|t| t.is_dir()))
            .take(16)
            .map(|d| d.path()),
    );
    let options = if w > h * 3 {
        ["hero", "header", "600x900"]
    } else if w > h {
        ["header", "hero", "600x900"]
    } else {
        ["600x900", "capsule", "header"]
    };
    for key in options {
        for dir in &dirs {
            if let Ok(entries) = fs::read_dir(dir) {
                for f in entries.flatten().take(80) {
                    let nm = f.file_name();
                    let s = nm.to_string_lossy();
                    if s.contains(key)
                        && !s.contains("blur")
                        && s.ends_with(".jpg")
                        && f.file_type().is_ok_and(|t| t.is_file())
                        && f.metadata().is_ok_and(|m| m.len() < 4 << 20)
                    {
                        return Some(f.path());
                    }
                }
            }
        }
    }
    None
}
/// Finds the avatar of the most recently used Steam account in `root`, falling back to the
/// newest cached avatar image.
pub fn avatar_in(root: &Path) -> Option<std::path::PathBuf> {
    const STEAM_ID64_BASE: u64 = 76561197960265728;
    let cache = root.join("config/avatarcache");
    let mut users: Vec<(std::time::SystemTime, u64)> = fs::read_dir(root.join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|d| {
            let id = d.file_name().to_string_lossy().parse::<u64>().ok()?;
            let mtime = d
                .path()
                .join("config/localconfig.vdf")
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            Some((mtime, id))
        })
        .collect();
    users.sort_by_key(|&(mtime, id)| (std::cmp::Reverse(mtime), id));
    for (_, id32) in users {
        let id64 = STEAM_ID64_BASE.saturating_add(id32);
        for ext in ["png", "jpg"] {
            let path = cache.join(format!("{id64}.{ext}"));
            if path.is_file() {
                return Some(path);
            }
        }
    }
    let mut fallback: Vec<(std::time::SystemTime, std::path::PathBuf)> = fs::read_dir(&cache)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let path = f.path();
            let ext = path.extension()?.to_str()?;
            if !matches!(ext, "png" | "jpg") || !f.file_type().ok()?.is_file() {
                return None;
            }
            let mtime = f
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            Some((mtime, path))
        })
        .collect();
    fallback.sort_by_key(|(mtime, path)| (std::cmp::Reverse(*mtime), path.clone()));
    fallback.into_iter().next().map(|(_, p)| p)
}

/// The avatar for the installed Steam directory.
pub fn avatar() -> Option<std::path::PathBuf> {
    avatar_in(&root())
}

#[test]
fn recent() {
    let h = history(
        "\"apps\"\n{\n\"12\"\n{\n\"LastPlayed\" \"99\"\n\"Playtime\" \"45\"\n}\n}\n\"Playtime\" \"999\"",
    );
    assert_eq!((h[&12].last, h[&12].minutes), (99, 45));
}
#[test]
fn cache() {
    let mut b = vec![];
    for k in 0..3u32 {
        b.push(if k == 2 { 1 } else { 0 });
        b.extend(k.to_le_bytes())
    }
    b.extend(b"Demo\0");
    let keys = [b"appinfo".as_slice(), b"common", b"name"];
    assert_eq!(name(&b, &keys).as_deref(), Some("Demo"));
    for i in 0..b.len() {
        assert!(name(&b[..i], &keys).is_none())
    }
}
#[test]
fn avatar_lookup() {
    let dir = std::env::temp_dir().join(format!("q1-avatar-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("userdata/42/config")).unwrap();
    fs::create_dir_all(dir.join("config/avatarcache")).unwrap();
    let other = dir.join("config/avatarcache/1.png");
    fs::write(&other, b"x").unwrap();
    // Fallback picks any cached avatar when the user's own file is absent.
    assert_eq!(avatar_in(&dir).as_deref(), Some(other.as_path()));
    let mine = dir.join(format!(
        "config/avatarcache/{}.png",
        76561197960265728u64 + 42
    ));
    fs::write(&mine, b"y").unwrap();
    // Userdata-matched SteamID64 wins over unrelated cached avatars.
    assert_eq!(avatar_in(&dir).as_deref(), Some(mine.as_path()));
    let _ = fs::remove_dir_all(&dir);
}
