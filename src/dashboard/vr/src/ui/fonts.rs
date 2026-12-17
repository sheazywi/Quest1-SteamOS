//! Steam serves its UI faces to the existing client. The panel keeps the four
//! blobs in process memory, and only the drawing thread creates FreeType faces.
use super::{C, fetch};
use std::{cell::OnceCell, ffi::c_long, ptr, rc::Rc, sync::OnceLock};

#[link(name = "freetype")]
unsafe extern "C" {
    fn FT_Init_FreeType(library: *mut C) -> i32;
    fn FT_Done_FreeType(library: C) -> i32;
    fn FT_New_Memory_Face(
        lib: C,
        bytes: *const u8,
        size: c_long,
        index: c_long,
        face: *mut C,
    ) -> i32;
    fn FT_Done_Face(face: C) -> i32;
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_ft_font_face_create_for_ft_face(face: C, flags: i32) -> C;
    fn cairo_font_face_set_user_data(
        face: C,
        key: *const i32,
        data: C,
        drop: unsafe extern "C" fn(C),
    ) -> i32;
    fn cairo_font_face_destroy(face: C);
    fn cairo_font_face_status(face: C) -> i32;
}

/// The FreeType library handle; dropped once the last face is released.
struct Library(C);
impl Drop for Library {
    fn drop(&mut self) {
        unsafe { FT_Done_FreeType(self.0) };
    }
}

/// What Cairo's font face keeps alive: the FT face and the library it came from.
struct Owner {
    _library: Rc<Library>,
    ft: C,
}
/// Cairo's user-data destructor: frees the FT face, then drops the library reference.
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
    /// Opens one of the in-memory font blobs as a Cairo font face; `None` on any FreeType/Cairo error.
    fn open(library: &Rc<Library>, bytes: &'static [u8]) -> Option<Self> {
        let mut ft_face = ptr::null_mut();
        // A scaled font can outlive the drawing context. Keep its FT face and
        // library alive until Cairo releases its own last reference.
        static KEY: i32 = 0;
        unsafe {
            if FT_New_Memory_Face(
                library.0,
                bytes.as_ptr(),
                bytes.len() as c_long,
                0,
                &mut ft_face,
            ) != 0
            {
                return None;
            }
            let owner = Box::into_raw(Box::new(Owner {
                _library: library.clone(),
                ft: ft_face,
            }))
            .cast();
            let face = Font(cairo_ft_font_face_create_for_ft_face(ft_face, 0));
            if cairo_font_face_status(face.0) != 0
                || cairo_font_face_set_user_data(face.0, &KEY, owner, release) != 0
            {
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
    /// Parses `q1-ui fonts`' pipe output: four little-endian `u32` length prefixes, each
    /// followed by a font file that must start with the TrueType tag.
    fn parse(data: Vec<u8>) -> Option<Self> {
        let mut ranges = [const { 0..0 }; 4];
        let mut offset = 0;
        for range in &mut ranges {
            let length =
                u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?) as usize;
            offset += 4;
            if length > 512 * 1024
                || !data
                    .get(offset..offset + length)?
                    .starts_with(b"\0\x01\0\0")
            {
                return None;
            }
            *range = offset..offset + length;
            offset += length;
        }
        (offset == data.len()).then_some(Self { data, ranges })
    }
}

static FILES: OnceLock<Files> = OnceLock::new();
thread_local! {
    static FACES: OnceCell<Vec<Option<Font>>> = const { OnceCell::new() };
}

/// Called by the existing refresh worker. Steam may not be ready on first boot.
pub(super) fn load() {
    if FILES.get().is_none()
        && let Some(files) =
            fetch::output_in("5", "/usr/local/bin/q1-ui", &["fonts"]).and_then(Files::parse)
    {
        let _ = FILES.set(files);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Face {
    Regular,
    Medium,
    Bold,
    Italic,
}
impl Face {
    /// The Cairo font face for this weight, opening all four lazily on first use.
    pub(super) fn handle(self) -> Option<C> {
        let files = FILES.get()?;
        FACES.with(|cell| {
            let fonts = cell.get_or_init(|| {
                let mut library_ptr = ptr::null_mut();
                if unsafe { FT_Init_FreeType(&mut library_ptr) } != 0 {
                    return Vec::new();
                }
                let library = Rc::new(Library(library_ptr));
                let faces: Vec<_> = files
                    .ranges
                    .iter()
                    .map(|range| Font::open(&library, &files.data[range.clone()]))
                    .collect();
                eprintln!(
                    "Orbit: {}/4 Steam font faces ready",
                    faces.iter().flatten().count()
                );
                faces
            });
            fonts.get(self as usize)?.as_ref().map(|font| font.0)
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
