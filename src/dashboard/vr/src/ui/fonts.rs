//! Steam serves its UI faces to the existing client. The panel keeps the four
//! blobs in process memory, and only the drawing thread creates FreeType faces.
use super::{C, fetch};
use std::{cell::OnceCell, ffi::c_long, ptr, rc::Rc, sync::OnceLock};

#[link(name = "freetype")]
unsafe extern "C" {
    fn FT_Init_FreeType(library: *mut C) -> i32;
    fn FT_Done_FreeType(library: C) -> i32;
    fn FT_New_Memory_Face(lib: C, bytes: *const u8, size: c_long, index: c_long, face: *mut C) -> i32;
    fn FT_Done_Face(face: C) -> i32;
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_ft_font_face_create_for_ft_face(face: C, flags: i32) -> C;
    fn cairo_font_face_set_user_data(face: C, key: *const i32, data: C, drop: unsafe extern "C" fn(C)) -> i32;
    fn cairo_font_face_destroy(face: C);
    fn cairo_font_face_status(face: C) -> i32;
}

struct Library(C);
impl Drop for Library {
    fn drop(&mut self) {
        unsafe { FT_Done_FreeType(self.0) };
    }
}

struct Owner {
    _library: Rc<Library>,
    ft: C,
}
unsafe extern "C" fn release(data: C) {
    let owner = unsafe { Box::from_raw(data.cast::<Owner>()) };
    unsafe { FT_Done_Face(owner.ft) };
}

struct Font(C);
impl Drop for Font {
    fn drop(&mut self) {
        unsafe { cairo_font_face_destroy(self.0) };
    }
}
impl Font {
    fn open(library: &Rc<Library>, bytes: &'static [u8]) -> Option<Self> {
        let mut ft = ptr::null_mut();
        // A scaled font can outlive the drawing context. Keep its FT face and
        // library alive until Cairo releases its own last reference.
        static KEY: i32 = 0;
        unsafe {
            if FT_New_Memory_Face(library.0, bytes.as_ptr(), bytes.len() as c_long, 0, &mut ft) != 0 {
                return None;
            }
            let owner = Box::into_raw(Box::new(Owner { _library: library.clone(), ft })).cast();
            let face = Font(cairo_ft_font_face_create_for_ft_face(ft, 0));
            if cairo_font_face_status(face.0) != 0 || cairo_font_face_set_user_data(face.0, &KEY, owner, release) != 0 {
                drop(face);
                release(owner);
                return None;
            }
            Some(face)
        }
    }
}

struct Files {
    data: Vec<u8>,
    ranges: [std::ops::Range<usize>; 4],
}
impl Files {
    fn parse(data: Vec<u8>) -> Option<Self> {
        let mut ranges = [const { 0..0 }; 4];
        let mut pos = 0;
        for r in &mut ranges {
            let len = u32::from_le_bytes(data.get(pos..pos+4)?.try_into().ok()?) as usize;
            pos += 4;
            if len > 512 * 1024 || !data.get(pos..pos+len)?.starts_with(b"\0\x01\0\0") {
                return None;
            }
            *r = pos..pos + len;
            pos += len;
        }
        (pos == data.len()).then_some(Self { data, ranges })
    }
}

static FILES: OnceLock<Files> = OnceLock::new();
thread_local! {
    static FACES: OnceCell<Vec<Option<Font>>> = const { OnceCell::new() };
}

/// Called by the existing refresh worker. Steam may not be ready on first boot.
pub(super) fn load() {
    if FILES.get().is_none()
        && let Some(files) = fetch::output_in("5", "/usr/local/bin/q1-ui", &["fonts"]).and_then(Files::parse)
    {
        let _ = FILES.set(files);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Face { Regular, Medium, Bold, Italic }
impl Face {
    pub(super) fn handle(self) -> Option<C> {
        let files = FILES.get()?;
        FACES.with(|slot| {
            let fonts = slot.get_or_init(|| {
                let mut lib = ptr::null_mut();
                if unsafe { FT_Init_FreeType(&mut lib) } != 0 {
                    return Vec::new();
                }
                let library = Rc::new(Library(lib));
                let fonts: Vec<_> = files.ranges.iter()
                    .map(|r| Font::open(&library, &files.data[r.clone()])).collect();
                eprintln!("Orbit: {}/4 Steam font faces ready", fonts.iter().flatten().count());
                fonts
            });
            fonts.get(self as usize)?.as_ref().map(|f| f.0)
        })
    }
}

#[test]
fn validate_font_pipe_before_using_freetype() {
    let mut data = [4, 0, 0, 0, 0, 1, 0, 0].repeat(4);
    assert!(Files::parse(data.clone()).is_some());
    data[2] = 10;
    assert!(Files::parse(data.clone()).is_none());
    data[2] = 0;
    data.pop();
    assert!(Files::parse(data).is_none());
}
