//! Keep a small working set of text only. Artwork already has a separate capped cache.
use crate::ui::{Row, View};
use std::time::{Duration, Instant};

/// Cached page text is dropped after this long.
const LIFETIME: Duration = Duration::from_secs(300);
/// At most this many pages are cached at once.
const MAX_ENTRIES: usize = 8;
/// Total cached text size limit in bytes.
const MAX_BYTES: usize = 512 * 1024;

/// Each entry: `(view, cached at, rows, approximate byte size)`.
#[derive(Default)]
pub struct Pages(Vec<(View, Instant, Vec<Row>, usize)>);

/// Cache key: all Steam settings pages share one entry.
fn key(view: View) -> View {
    match view {
        View::SteamSettings(_) => View::SteamSettings(0),
        _ => view,
    }
}

impl Pages {
    /// True if `view` has a fresh cached page.
    pub fn contains(&self, view: View) -> bool {
        self.0
            .iter()
            .any(|(v, t, _, _)| *v == key(view) && t.elapsed() < LIFETIME)
    }

    /// The cached rows for `view`, if fresh.
    pub fn get(&self, view: View) -> Option<Vec<Row>> {
        self.0
            .iter()
            .find(|(v, t, _, _)| *v == key(view) && t.elapsed() < LIFETIME)
            .map(|(_, _, rows, _)| rows.clone())
    }

    /// Caches `rows` for `view`, evicting the oldest entries to stay under the limits.
    /// Only page types that are slow to fetch are cached.
    pub fn put(&mut self, view: View, rows: &[Row]) {
        if !matches!(
            view,
            View::Game(_)
                | View::StoreItem(_)
                | View::Profile
                | View::Downloads
                | View::SteamSettings(_)
                | View::Options(crate::options::Tab::System)
        ) {
            return;
        }
        let view = key(view);
        self.0.retain(|(v, ..)| *v != view);
        let bytes = std::mem::size_of_val(rows)
            + rows
                .iter()
                .map(|r| r.title.len() + r.detail.len() + r.key.len() + r.saved.len())
                .sum::<usize>();
        if bytes > MAX_BYTES {
            return;
        }
        while self.0.len() >= MAX_ENTRIES
            || self.0.iter().map(|entry| entry.3).sum::<usize>() + bytes > MAX_BYTES
        {
            self.0.remove(0);
        }
        self.0.push((view, Instant::now(), rows.to_vec(), bytes));
    }
}

#[test]
fn metadata_stays_bounded_and_settings_share_one_query() {
    let mut c = Pages::default();
    for i in 1..=9 {
        c.put(View::Game(i), &[Row::default()]);
    }
    assert!(c.get(View::Game(1)).is_none());
    assert!(c.get(View::Game(9)).is_some());
    c.put(View::SteamSettings(2), &[Row::default()]);
    assert!(c.get(View::SteamSettings(4)).is_some());
    c.put(
        View::Profile,
        &[Row {
            title: "x".repeat(524288),
            ..Default::default()
        }],
    );
    assert!(c.get(View::Profile).is_none());
}
