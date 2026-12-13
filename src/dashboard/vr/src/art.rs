use crate::library;
use std::{
    collections::VecDeque,
    ffi::{CString, c_char, c_void},
};
type Ptr = *mut c_void;
#[link(name = "gdk_pixbuf-2.0")]
unsafe extern "C" {
    fn gdk_pixbuf_new_from_file_at_scale(
        path: *const c_char,
        w: i32,
        h: i32,
        preserve: i32,
        error: Ptr,
    ) -> Ptr;
    fn gdk_pixbuf_get_width(p: Ptr) -> i32;
    fn gdk_pixbuf_get_height(p: Ptr) -> i32;
    fn gdk_pixbuf_get_rowstride(p: Ptr) -> i32;
    fn gdk_pixbuf_get_n_channels(p: Ptr) -> i32;
    fn gdk_pixbuf_get_pixels(p: Ptr) -> *const u8;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_unref(p: Ptr);
}
struct Image(Ptr);
impl Drop for Image {
    fn drop(&mut self) {
        unsafe { g_object_unref(self.0) }
    }
}
type Key = (u32, i32, i32);
pub fn path_id(path: &std::path::Path) -> u32 {
    path.as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(2166136261u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619))
}
const LIMIT: usize = 3 << 20;
#[derive(Default)]
pub struct Cache {
    items: VecDeque<(Key, Vec<u8>)>,
    bytes: usize,
}
fn load(path: &std::path::Path, w: i32, h: i32) -> Option<Vec<u8>> {
    let path = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    unsafe {
        let ptr = gdk_pixbuf_new_from_file_at_scale(path.as_ptr(), w, h, 0, std::ptr::null_mut());
        if ptr.is_null() {
            return None;
        }
        let _image = Image(ptr);
        let stride = gdk_pixbuf_get_rowstride(ptr);
        let c = gdk_pixbuf_get_n_channels(ptr);
        let pixels = gdk_pixbuf_get_pixels(ptr);
        if pixels.is_null()
            || gdk_pixbuf_get_width(ptr) != w
            || gdk_pixbuf_get_height(ptr) != h
            || !(3..=4).contains(&c)
            || stride < w * c
        {
            return None;
        }
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let row = std::slice::from_raw_parts(
                pixels.add(y as usize * stride as usize),
                (w * c) as usize,
            );
            for rgb in row.chunks_exact(c as usize) {
                out.extend_from_slice(&[rgb[2], rgb[1], rgb[0], 255])
            }
        }
        Some(out)
    }
}
fn decode((id, w, h): Key) -> Option<Vec<u8>> {
    load(
        &library::cover(&library::root().join("appcache/librarycache"), id, w > h)?,
        w,
        h,
    )
}
impl Cache {
    pub fn get(&mut self, key: Key) -> Option<&mut [u8]> {
        self.fetch(key, None)
    }
    // An image from any file: the viewer's screenshots are not in Steam's cover cache.
    #[allow(dead_code)] // used by the screenshot viewer
    pub fn file(&mut self, key: Key, path: &std::path::Path) -> Option<&mut [u8]> {
        self.fetch(key, Some(path.to_path_buf()))
    }
    fn fetch(&mut self, key: Key, path: Option<std::path::PathBuf>) -> Option<&mut [u8]> {
        if !(1..=512).contains(&key.1) || !(1..=320).contains(&key.2) {
            return None;
        }
        if let Some(idx) = self.items.iter().position(|v| v.0 == key) {
            let item = self.items.remove(idx)?;
            self.items.push_front(item)
        } else {
            let bytes = (key.1 * key.2 * 4) as usize;
            while self.items.len() >= 32 || self.bytes + bytes > LIMIT {
                self.bytes -= self.items.pop_back()?.1.len()
            }
            let data = match path {
                Some(path) => load(&path, key.1, key.2),
                None => decode(key),
            }
            .unwrap_or_default();
            self.bytes += data.len();
            self.items.push_front((key, data))
        }
        let data = &mut self.items.front_mut()?.1;
        (!data.is_empty()).then_some(data.as_mut_slice())
    }
}
#[test]
fn file_decode() {
    let dir = std::env::temp_dir().join(format!("q1-art-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.bmp");
    // 2x2 24-bit BMP: bottom-up rows of 2 BGR pixels padded to 4 bytes.
    let row = [0u8, 0, 255, 0, 255, 0, 0, 0];
    let mut b = b"BM".to_vec();
    b.extend_from_slice(&70u32.to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&2i32.to_le_bytes());
    b.extend_from_slice(&2i32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&[0; 16]);
    b.extend_from_slice(&row);
    b.extend_from_slice(&row);
    std::fs::write(&path, &b).unwrap();
    let mut cache = Cache::default();
    assert!(cache.file((1, 2, 2), &path).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cache_limit() {
    let mut cache = Cache::default();
    assert!(cache.get((0, 513, 320)).is_none());
    for i in 0..40 {
        cache.get((i, 1, 1));
    }
    assert!(cache.items.len() <= 32 && cache.bytes <= LIMIT);
    // A file that is not an image degrades to None, like a missing cover.
    assert!(
        cache
            .file((99, 1, 1), std::path::Path::new("/nonexistent/x.png"))
            .is_none()
    )
}
