//! Persistence of the saved map identity and the map database backup on `/data`.
use super::*;
use std::path::PathBuf;
pub const DB: &str = "/vision/insideout/mapdb";
pub const BAK: &str = "/data/misc/tracking/mapdb.bak";

/// Every file of the map database (relative path, size, modification time); equal signatures
/// mean the database did not change between two reads.
pub type Signature = Vec<(PathBuf, u64, SystemTime)>;
pub fn signature(root: &Path) -> io::Result<Signature> {
    fn walk(root: &Path, path: &Path, items: &mut Signature) -> io::Result<()> {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let p = entry.path();
            let meta = entry.metadata()?;
            if meta.is_dir() {
                walk(root, &p, items)?
            } else if meta.is_file() {
                items.push((
                    p.strip_prefix(root).unwrap().to_owned(),
                    meta.len(),
                    meta.modified()?,
                ))
            } else {
                return Err(io::Error::other("unexpected map entry"));
            }
        }
        Ok(())
    }
    let mut items = vec![];
    walk(root, root, &mut items)?;
    items.sort();
    Ok(items)
}
/// Writes `value` with a trailing newline via a temporary file and an atomic rename.
pub fn atomic(path: &str, value: &str) -> io::Result<()> {
    let tmp = format!("{path}.tmp");
    fs::write(&tmp, format!("{value}\n"))?;
    fs::rename(tmp, path)
}
fn remove_dir(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
/// Forgets the saved map identity, anchors and backups.
pub fn drop_saved() -> io::Result<()> {
    for name in [MAP, ANCHOR, ROOM, REFS] {
        if let Err(e) = fs::remove_file(name) {
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e);
            }
        }
    }
    remove_dir(Path::new(BAK))?;
    remove_dir(&Path::new(BAK).with_extension("previous"))
}
/// Copies a directory tree with a time limit, then syncs it to storage.
fn copy(src: &Path, dst: &Path) -> io::Result<()> {
    let result = Command::new("timeout")
        .args(["-k", "1", "20", "cp", "-a"])
        .arg(src)
        .arg(dst)
        .output()?;
    if !result.status.success() {
        return Err(io::Error::other("map copy failed"));
    }
    if !Command::new("timeout")
        .args(["-k", "1", "20", "sync"])
        .output()?
        .status
        .success()
    {
        return Err(io::Error::other("map sync failed"));
    }
    Ok(())
}
/// Copies the map database to `bak`, keeping the previous backup as `.previous`, and verifies
/// the database did not change while it was copied.
pub fn backup(db: &Path, bak: &Path, sig: &Signature) -> io::Result<()> {
    let tmp = bak.with_extension("staging");
    let old = bak.with_extension("previous");
    remove_dir(&tmp)?;
    copy(db, &tmp)?;
    if sig.is_empty() || signature(&tmp)? != *sig || signature(db)? != *sig {
        return Err(io::Error::other("map changed during backup"));
    }
    if bak.exists() {
        remove_dir(&old)?;
        fs::rename(bak, &old)?
    }
    if let Err(e) = fs::rename(tmp, bak) {
        if old.exists() {
            fs::rename(old, bak)?
        }
        return Err(e);
    }
    remove_dir(&old)
}
/// Restores the map database into `db` when it is missing or empty, preferring the backup and
/// falling back to the previous one.
pub fn restore(db: &Path, bak: &Path) -> io::Result<()> {
    let old = bak.with_extension("previous");
    let source = if !bak.exists() && old.exists() {
        &old
    } else {
        bak
    };
    if !source.exists() || signature(source)?.is_empty() {
        return Ok(());
    }
    if db.exists() && !signature(db)?.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(db)?;
    copy(&source.join("."), db)
}
#[test]
fn snapshots() {
    let tmp = std::env::temp_dir().join(format!("snapshot-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    let db = tmp.join("data");
    let bak = tmp.join("map.bak");
    fs::create_dir(&db).unwrap();
    let f = db.join("fixture");
    fs::write(&f, "first").unwrap();
    let sig = signature(&db).unwrap();
    backup(&db, &bak, &sig).unwrap();
    fs::write(&f, "second").unwrap();
    assert!(backup(&db, &bak, &sig).is_err());
    restore(&db, &bak).unwrap();
    assert_eq!(fs::read_to_string(&f).unwrap(), "second");
    fs::remove_file(&f).unwrap();
    restore(&db, &bak).unwrap();
    assert_eq!(fs::read_to_string(&f).unwrap(), "first");
    fs::remove_dir_all(tmp).unwrap();
}
