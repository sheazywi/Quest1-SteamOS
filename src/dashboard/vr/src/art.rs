//! Pictures (covers, avatars, screenshots), decoded away from the page that shows them.
//!
//! A page asks for what it shows; what is not decoded yet comes back as `Art::Loading` and the page draws a blank
//! card. Two threads decode, and `poll` tells the loop when to draw again. Decoding on the drawing thread froze the
//! panel: 305 ms for the first Home, 309 ms for the library, 450 ms for the PC games (headset, 2026-12-14).
//!
//! JPEG through TurboJPEG, shrunk while it is decoded, PNG through cairo. gdk-pixbuf did it before: its loader starts a
//! sandbox and a decoder process for it (glycin), and a cover took some 50 ms.
use crate::library;
use std::{
    collections::VecDeque,
    ffi::{CString, c_char, c_int, c_ulong, c_void},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, mpsc},
};
type Ptr = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy)]
struct Factor {
    num: c_int,
    denom: c_int,
}
#[link(name = "turbojpeg")]
unsafe extern "C" {
    fn tjInitDecompress() -> Ptr;
    fn tjDestroy(h: Ptr) -> c_int;
    fn tjGetScalingFactors(n: *mut c_int) -> *const Factor;
    fn tjDecompressHeader3(
        h: Ptr,
        data: *const u8,
        size: c_ulong,
        w: *mut c_int,
        h: *mut c_int,
        subsampling: *mut c_int,
        colours: *mut c_int,
    ) -> c_int;
    fn tjDecompress2(
        h: Ptr,
        data: *const u8,
        size: c_ulong,
        out: *mut u8,
        w: c_int,
        pitch: c_int,
        h: c_int,
        format: c_int,
        flags: c_int,
    ) -> c_int;
}
const TJPF_BGRA: c_int = 8;
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_image_surface_create_from_png(path: *const c_char) -> Ptr;
    fn cairo_surface_status(s: Ptr) -> i32;
    fn cairo_surface_destroy(s: Ptr);
    fn cairo_image_surface_get_data(s: Ptr) -> *const u8;
    fn cairo_image_surface_get_width(s: Ptr) -> i32;
    fn cairo_image_surface_get_height(s: Ptr) -> i32;
    fn cairo_image_surface_get_stride(s: Ptr) -> i32;
    fn cairo_image_surface_get_format(s: Ptr) -> i32;
}

/// Decoded, cropped to the asked size, corners cut: cairo's premultiplied ARGB.
pub struct Picture {
    pub px: Vec<u8>,
    /// The picture's average colour.
    pub tint: u32,
}
#[derive(Clone)]
pub enum Art {
    Ready(Arc<Picture>),
    Loading,
    Missing,
}
#[derive(Clone)]
enum Source {
    Game(u32),
    File(PathBuf),
}
type Key = (u64, i32, i32);
type Job = (Key, Source);
fn path_id(path: &Path) -> u64 {
    // above the 32 bits of an app id
    path.as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf29ce484222325u64, |h, &b| {
            (h ^ b as u64).wrapping_mul(0x100000001b3)
        })
        | 1 << 63
}
/// About 90 library covers: several screens of scrolling both ways.
const LIMIT: usize = 12 << 20;
/// Kept while the dashboard is closed, so that it opens with its pictures.
const IDLE: usize = 2 << 20;

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    busy: Vec<Key>,
    quit: bool,
}
type Shared = Arc<(Mutex<Queue>, Condvar)>;
pub struct Cache {
    items: VecDeque<(Key, Option<Arc<Picture>>)>,
    bytes: usize,
    shared: Shared,
    done: Option<mpsc::Receiver<(Key, Option<Picture>)>>,
}
impl Default for Cache {
    fn default() -> Self {
        Self {
            items: VecDeque::new(),
            bytes: 0,
            shared: Default::default(),
            done: None,
        }
    }
}
impl Drop for Cache {
    fn drop(&mut self) {
        if let Ok(mut q) = self.shared.0.lock() {
            q.quit = true;
        }
        self.shared.1.notify_all();
    }
}

/// 32 bits a pixel, B G R A.
struct Bitmap {
    px: Vec<u8>,
    w: i32,
    h: i32,
}
/// Whether `w` x `h` scaled by `n / d` still covers `tw` x `th`.
fn covers((w, h): (i32, i32), (tw, th): (i32, i32), n: i32, d: i32) -> bool {
    let scaled = |v: i32| (v * n + d - 1) / d;
    scaled(w) >= tw && scaled(h) >= th
}
fn jpeg(data: &[u8], size: (i32, i32)) -> Option<Bitmap> {
    unsafe {
        let t = tjInitDecompress();
        if t.is_null() {
            return None;
        }
        let out = (|| {
            let (mut w, mut h, mut sub, mut colours, len) = (0, 0, 0, 0, data.len() as c_ulong);
            if tjDecompressHeader3(
                t,
                data.as_ptr(),
                len,
                &mut w,
                &mut h,
                &mut sub,
                &mut colours,
            ) != 0
                || !(1..=8192).contains(&w)
                || !(1..=8192).contains(&h)
            {
                return None;
            }
            // The smallest size the decoder gives that still covers the picture asked for.
            let mut n = 0;
            let list = tjGetScalingFactors(&mut n);
            let list = if list.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(list, n.max(0) as usize)
            };
            let f = list
                .iter()
                .filter(|f| f.num > 0 && f.num <= f.denom && covers((w, h), size, f.num, f.denom))
                .min_by_key(|f| f.num * 64 / f.denom)
                .copied()
                .unwrap_or(Factor { num: 1, denom: 1 });
            let scaled = |v: i32| (v * f.num + f.denom - 1) / f.denom;
            let (w, h) = (scaled(w), scaled(h));
            if w as i64 * h as i64 > 4 << 20 {
                return None;
            }
            let mut px = vec![0; (w * h * 4) as usize];
            (tjDecompress2(
                t,
                data.as_ptr(),
                len,
                px.as_mut_ptr(),
                w,
                w * 4,
                h,
                TJPF_BGRA,
                0,
            ) == 0)
                .then_some(Bitmap { px, w, h })
        })();
        tjDestroy(t);
        out
    }
}
fn png(path: &Path) -> Option<Bitmap> {
    let path = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    unsafe {
        let s = cairo_image_surface_create_from_png(path.as_ptr());
        let out = (|| {
            let (w, h) = (
                cairo_image_surface_get_width(s),
                cairo_image_surface_get_height(s),
            );
            let (data, stride) = (
                cairo_image_surface_get_data(s),
                cairo_image_surface_get_stride(s),
            );
            // 0 and 1: ARGB32 and RGB24
            if cairo_surface_status(s) != 0
                || data.is_null()
                || !(0..=1).contains(&cairo_image_surface_get_format(s))
                || !(1..=4096).contains(&w)
                || !(1..=4096).contains(&h)
                || stride < w * 4
            {
                return None;
            }
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                px.extend_from_slice(std::slice::from_raw_parts(
                    data.add(y * stride as usize),
                    w as usize * 4,
                ));
            }
            Some(Bitmap { px, w, h })
        })();
        cairo_surface_destroy(s);
        out
    }
}
/// The middle of the bitmap, as large as the shape `w` x `h` allows (a cover is never stretched), at that size.
fn fit(b: &Bitmap, w: i32, h: i32) -> Vec<u8> {
    let step = (b.w as f32 / w as f32).min(b.h as f32 / h as f32);
    let spots = |n: i32, of: i32| -> Vec<(usize, usize, u32)> {
        let from = (of as f32 - n as f32 * step) / 2.;
        (0..n)
            .map(|i| {
                let at = (from + (i as f32 + 0.5) * step - 0.5).clamp(0., (of - 1) as f32);
                let low = at as usize;
                (
                    low,
                    (low + 1).min(of as usize - 1),
                    ((at - low as f32) * 256.) as u32,
                )
            })
            .collect()
    };
    let (xs, ys) = (spots(w, b.w), spots(h, b.h));
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for (y0, y1, fy) in ys {
        let (top, low) = (
            &b.px[y0 * b.w as usize * 4..],
            &b.px[y1 * b.w as usize * 4..],
        );
        for &(x0, x1, fx) in &xs {
            for c in 0..3 {
                let line = |p: &[u8]| p[x0 * 4 + c] as u32 * (256 - fx) + p[x1 * 4 + c] as u32 * fx;
                out.push(((line(top) * (256 - fy) + line(low) * fy + 32768) >> 16) as u8);
            }
            out.push(255);
        }
    }
    out
}
fn load(path: &Path, w: i32, h: i32) -> Option<Picture> {
    if path.metadata().ok().filter(|m| m.is_file())?.len() > 16 << 20 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let bitmap = if data.starts_with(&[0xff, 0xd8]) {
        jpeg(&data, (w, h))?
    } else if data.starts_with(b"\x89PNG") {
        png(path)?
    } else {
        return None;
    };
    let mut px = fit(&bitmap, w, h);
    let mut sum = [0u64; 3];
    for p in px.chunks_exact(4) {
        for i in 0..3 {
            sum[i] += p[i] as u64;
        }
    }
    let n = (w * h) as u64;
    let tint = ((sum[2] / n) << 16 | (sum[1] / n) << 8 | sum[0] / n) as u32;
    corners(&mut px, w, h);
    Some(Picture { px, tint })
}
/// The corner radius of a picture this size (SteamOS uses crisp 3 px corners on covers and avatars).
pub fn radius(_w: i32, _h: i32) -> i32 {
    3
}
fn corners(px: &mut [u8], w: i32, h: i32) {
    let r = radius(w, h).min(w / 2).min(h / 2);
    for y in 0..r {
        for x in 0..r {
            let (dx, dy) = (r as f32 - x as f32 - 0.5, r as f32 - y as f32 - 0.5);
            let cover = (r as f32 - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0., 1.);
            if cover >= 1. {
                continue;
            }
            for (x, y) in [
                (x, y),
                (w - 1 - x, y),
                (x, h - 1 - y),
                (w - 1 - x, h - 1 - y),
            ] {
                let at = ((y * w + x) * 4) as usize;
                for v in &mut px[at..at + 4] {
                    *v = (*v as f32 * cover).round() as u8; // premultiplied: the colour fades with the alpha
                }
            }
        }
    }
}
fn decode((_, w, h): Key, source: &Source) -> Option<Picture> {
    match source {
        Source::File(path) => load(path, w, h),
        Source::Game(id) => {
            let root = library::root().join("appcache/librarycache");
            load(&library::cover(&root, *id, w, h)?, w, h)
        }
    }
}
fn worker(shared: Shared, done: mpsc::Sender<(Key, Option<Picture>)>) {
    loop {
        let Ok(mut q) = shared.0.lock() else { return };
        let (key, source) = loop {
            if q.quit {
                return;
            }
            if let Some(job) = q.jobs.pop_front() {
                break job;
            }
            let Ok(next) = shared.1.wait(q) else { return };
            q = next;
        };
        q.busy.push(key);
        drop(q);
        if done.send((key, decode(key, &source))).is_err() {
            return;
        }
    }
}
impl Cache {
    pub fn game(&mut self, id: u32, w: i32, h: i32) -> Art {
        self.fetch((id as u64, w, h), || Source::Game(id))
    }
    /// A picture from any file: screenshots, avatars, the store's pictures.
    pub fn file(&mut self, path: &Path, w: i32, h: i32) -> Art {
        self.fetch((path_id(path), w, h), || Source::File(path.to_owned()))
    }
    /// Called before a page is drawn: what it does not ask for again was scrolled away, and is not decoded.
    pub fn begin(&mut self) {
        if let Ok(mut q) = self.shared.0.lock() {
            q.jobs.clear()
        }
    }
    /// Called after it: wakes the threads for what is missing.
    pub fn end(&mut self) {
        if self.shared.0.lock().is_ok_and(|q| q.jobs.is_empty()) {
            return;
        }
        if self.done.is_none() {
            let (tx, rx) = mpsc::channel();
            for _ in 0..2 {
                let (shared, tx) = (self.shared.clone(), tx.clone());
                let _ = std::thread::Builder::new()
                    .name("q1-art".into())
                    .stack_size(512 * 1024)
                    .spawn(move || worker(shared, tx));
            }
            self.done = Some(rx);
        }
        self.shared.1.notify_all();
    }
    /// Takes in what was decoded since the last call; true when the page should be drawn again.
    pub fn poll(&mut self) -> bool {
        let mut any = false;
        while let Some((key, picture)) = self.done.as_ref().and_then(|rx| rx.try_recv().ok()) {
            any = true;
            if let Ok(mut q) = self.shared.0.lock() {
                q.busy.retain(|k| *k != key); // until here, so that a page drawn in between does not ask again
            }
            let bytes = picture.as_ref().map_or(0, |p| p.px.len());
            self.trim(LIMIT - bytes.min(LIMIT));
            self.bytes += bytes;
            self.items.push_front((key, picture.map(Arc::new)));
        }
        any
    }
    #[cfg(test)]
    pub fn loading(&self) -> bool {
        self.shared
            .0
            .lock()
            .is_ok_and(|q| !q.jobs.is_empty() || !q.busy.is_empty())
    }
    /// Pictures that were not there may have been downloaded since: look again.
    pub fn retry_missing(&mut self) {
        self.items.retain(|i| i.1.is_some())
    }
    pub fn rest(&mut self) {
        self.begin();
        self.trim(IDLE)
    }
    fn trim(&mut self, limit: usize) {
        while self.bytes > limit || self.items.len() > 512 {
            let Some((_, old)) = self.items.pop_back() else {
                break;
            };
            self.bytes -= old.map_or(0, |p| p.px.len());
        }
    }
    fn fetch(&mut self, key: Key, source: impl FnOnce() -> Source) -> Art {
        if !(1..=960).contains(&key.1) || !(1..=540).contains(&key.2) {
            return Art::Missing;
        }
        if let Some(at) = self.items.iter().position(|v| v.0 == key) {
            let item = self.items.remove(at).unwrap();
            let art = item.1.clone().map_or(Art::Missing, Art::Ready);
            self.items.push_front(item);
            return art;
        }
        if let Ok(mut q) = self.shared.0.lock()
            && !q.busy.contains(&key)
            && !q.jobs.iter().any(|j| j.0 == key)
        {
            q.jobs.push_back((key, source()))
        }
        Art::Loading
    }
}
#[cfg(test)]
pub fn wait(cache: &mut Cache) {
    cache.end();
    for _ in 0..5000 {
        if !cache.loading() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
        cache.poll();
    }
    panic!("pictures never came");
}
/// A PNG of one colour for the tests, in the temporary folder.
#[cfg(test)]
pub fn test_png(name: &str, colour: u32) -> PathBuf {
    unsafe extern "C" {
        fn cairo_image_surface_create_for_data(
            p: *mut u8,
            f: i32,
            w: i32,
            h: i32,
            stride: i32,
        ) -> Ptr;
        fn cairo_surface_write_to_png(s: Ptr, path: *const c_char) -> i32;
    }
    let path = std::env::temp_dir().join(format!("q1-{name}-{}.png", std::process::id()));
    let file = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    let mut px = vec![0xff000000 | colour; 64];
    unsafe {
        let s = cairo_image_surface_create_for_data(px.as_mut_ptr().cast(), 0, 8, 8, 32);
        assert_eq!(cairo_surface_write_to_png(s, file.as_ptr()), 0);
        cairo_surface_destroy(s);
    }
    path
}
#[test]
fn png_decode() {
    let path = test_png("decode", 0x204060);
    let mut cache = Cache::default();
    assert!(matches!(cache.file(&path, 20, 30), Art::Loading));
    wait(&mut cache);
    let Art::Ready(p) = cache.file(&path, 20, 30) else {
        panic!("not decoded")
    };
    assert_eq!((p.px.len(), p.tint), (20 * 30 * 4, 0x204060));
    assert_eq!(p.px[..4], [0, 0, 0, 0]); // the corner is cut
    assert_eq!(p.px[(15 * 20 + 10) * 4..][..4], [0x60, 0x40, 0x20, 255]);
    let _ = std::fs::remove_file(path);
}
#[test]
fn jpeg_decode() {
    unsafe extern "C" {
        fn tjInitCompress() -> Ptr;
        fn tjCompress2(
            h: Ptr,
            src: *const u8,
            w: c_int,
            pitch: c_int,
            h: c_int,
            format: c_int,
            out: *mut *mut u8,
            size: *mut c_ulong,
            sub: c_int,
            quality: c_int,
            flags: c_int,
        ) -> c_int;
        fn tjFree(p: *mut u8);
    }
    // 600x900: red on the left half, blue on the right
    let px: Vec<u8> = (0..600 * 900)
        .flat_map(|i| {
            if i % 600 < 300 {
                [0, 0, 255, 255]
            } else {
                [255, 0, 0, 255]
            }
        })
        .collect();
    let data = unsafe {
        let (t, mut out, mut size) = (tjInitCompress(), std::ptr::null_mut(), 0);
        assert_eq!(
            tjCompress2(
                t,
                px.as_ptr(),
                600,
                2400,
                900,
                TJPF_BGRA,
                &mut out,
                &mut size,
                0,
                90,
                0
            ),
            0
        );
        let data = std::slice::from_raw_parts(out, size as usize).to_vec();
        tjFree(out);
        tjDestroy(t);
        data
    };
    let b = jpeg(&data, (143, 214)).unwrap();
    assert!((143..200).contains(&b.w) && b.h >= 214, "{} x {}", b.w, b.h);
    let small = fit(&b, 143, 214);
    let at = |x: usize| &small[(100 * 143 + x) * 4..][..4];
    assert!(at(20)[2] > 240 && at(20)[0] < 15 && at(120)[0] > 240 && at(120)[2] < 15);
    assert!(jpeg(&data[..300], (143, 214)).is_none() || data.len() < 300);
    assert!(jpeg(b"\xff\xd8 not a picture", (10, 10)).is_none());
}
#[test]
fn cache_limit() {
    let mut cache = Cache::default();
    assert!(matches!(cache.game(0, 961, 320), Art::Missing));
    let picture = || {
        Some(Arc::new(Picture {
            px: vec![0; 1 << 20],
            tint: 0,
        }))
    };
    for i in 0..40 {
        cache.trim(LIMIT - (1 << 20));
        cache.bytes += 1 << 20;
        cache.items.push_front(((i, 1, 1), picture()));
    }
    assert!(cache.items.len() == 12 && cache.bytes == LIMIT);
    cache.rest();
    assert!(cache.bytes <= IDLE);
    // A file that is not a picture ends as missing, like a cover Steam does not have.
    let none = Path::new("/nonexistent/x.png");
    assert!(matches!(cache.file(none, 4, 4), Art::Loading));
    wait(&mut cache);
    assert!(matches!(cache.file(none, 4, 4), Art::Missing));
    // Asked by a page that is gone before a thread took it: forgotten.
    cache.file(Path::new("/nonexistent/y.png"), 4, 4);
    cache.begin();
    assert!(!cache.loading());
}
