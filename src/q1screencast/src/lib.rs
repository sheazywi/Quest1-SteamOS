//! q1screencast: ScreenCast portal backend for Steam's X screen (:1).
//!
//! D-Bus portal (`org.freedesktop.impl.portal.ScreenCast` and `Session`), session policy,
//! cursor alpha blending, and NEON-accelerated BT.709 full-range BGRx -> NV12 conversion
//! live in Rust; `bridge.c` provides the thin PipeWire SPA + X11/XShm/XDamage shim.

use std::{
    collections::HashMap,
    ffi::c_void,
    sync::{Arc, Mutex},
};
use zbus::{
    blocking::Connection,
    interface,
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Structure, Value},
};

const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.quest1";
const OBJ_PATH: &str = "/org/freedesktop/portal/desktop";
const SPA_ID_INVALID: u32 = u32::MAX;
/// Portal cursor mode used until the client selects one: 2 = embedded (drawn into the frame).
const DEFAULT_CURSOR_MODE: u32 = 2;

#[cfg(not(test))]
unsafe extern "C" {
    fn q1sc_pw_start(
        cursor_mode: u32,
        out_w: *mut i32,
        out_h: *mut i32,
        out_node: *mut u32,
    ) -> *mut c_void;
    fn q1sc_pw_stop(handle: *mut c_void);
}

#[cfg(test)]
unsafe fn q1sc_pw_start(
    _cursor_mode: u32,
    out_w: *mut i32,
    out_h: *mut i32,
    out_node: *mut u32,
) -> *mut c_void {
    *out_w = 1280;
    *out_h = 720;
    *out_node = 42;
    std::ptr::NonNull::<u8>::dangling().as_ptr().cast()
}

#[cfg(test)]
unsafe fn q1sc_pw_stop(_handle: *mut c_void) {}

// --- BT.709 full-range BGRx -> NV12 conversion (2x2 chroma average) ---

/// Converts pixels from `start` to the end of two BGRx rows (`s0` top, `s1` bottom) into luma
/// rows `y0`/`y1` and interleaved U/V pairs in `c`, averaging each 2x2 block for chroma.
#[inline]
fn nv12_scalar(
    s0: &[u8],
    s1: &[u8],
    y0: &mut [u8],
    y1: &mut [u8],
    c: &mut [u8],
    start: usize,
    w: usize,
) {
    let mut i = start;
    while i + 1 < w {
        // BGRx pixels: each pixel occupies 4 bytes; only the first 3 (B, G, R) are used.
        let p00 = &s0[i * 4..i * 4 + 3];
        let p01 = &s0[(i + 1) * 4..(i + 1) * 4 + 3];
        let p10 = &s1[i * 4..i * 4 + 3];
        let p11 = &s1[(i + 1) * 4..(i + 1) * 4 + 3];

        let pixels = [p00, p01, p10, p11];
        let mut lumas = [0u8; 4];
        let mut r_sum = 0i32;
        let mut g_sum = 0i32;
        let mut b_sum = 0i32;
        for (pixel, dst) in pixels.iter().zip(&mut lumas) {
            let b = pixel[0] as i32;
            let g = pixel[1] as i32;
            let r = pixel[2] as i32;
            // BT.709 luma with rounding.
            *dst = ((54 * r + 183 * g + 19 * b + 128) >> 8) as u8;
            r_sum += r;
            g_sum += g;
            b_sum += b;
        }
        y0[i] = lumas[0];
        y0[i + 1] = lumas[1];
        y1[i] = lumas[2];
        y1[i + 1] = lumas[3];
        // 2x2 average with rounding.
        let r = (r_sum + 2) >> 2;
        let g = (g_sum + 2) >> 2;
        let b = (b_sum + 2) >> 2;
        // BT.709 full-range U and V with rounding and 128 bias.
        c[i] = (((-29 * r - 99 * g + 128 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
        c[i + 1] = (((128 * r - 116 * g - 12 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
        i += 2;
    }
}

#[cfg(target_arch = "aarch64")]
mod neon {
    use core::arch::aarch64::*;

    /// BT.709 luma for 8 pixels, using the same fixed-point weights as `nv12_scalar`.
    #[inline(always)]
    unsafe fn luma8(r: uint8x8_t, g: uint8x8_t, b: uint8x8_t) -> uint8x8_t {
        let y = vmull_u8(r, vdup_n_u8(54));
        let y = vmlal_u8(y, g, vdup_n_u8(183));
        let y = vmlal_u8(y, b, vdup_n_u8(19));
        vrshrn_n_u16(y, 8)
    }

    /// Luma for 16 deinterleaved BGRx pixels (lanes 2/1/0 are R/G/B).
    #[inline(always)]
    unsafe fn luma16(p: uint8x16x4_t) -> uint8x16_t {
        vcombine_u8(
            luma8(vget_low_u8(p.2), vget_low_u8(p.1), vget_low_u8(p.0)),
            luma8(vget_high_u8(p.2), vget_high_u8(p.1), vget_high_u8(p.0)),
        )
    }

    /// Averages 2x2 blocks across two rows, returning 8 rounded 16-bit averages.
    #[inline(always)]
    unsafe fn avg2x2(a: uint8x16_t, b: uint8x16_t) -> int16x8_t {
        vreinterpretq_s16_u16(vrshrq_n_u16(vpadalq_u8(vpaddlq_u8(a), b), 2))
    }

    /// Computes 8 chroma bytes from averaged r/g/b lanes with the given weights.
    #[inline(always)]
    unsafe fn chroma8(
        a: int16x8_t,
        ka: i16,
        b: int16x8_t,
        kb: i16,
        c: int16x8_t,
        kc: i16,
    ) -> uint8x8_t {
        let v = vmulq_n_s16(a, ka);
        let v = vmlaq_n_s16(v, b, kb);
        let v = vmlaq_n_s16(v, c, kc);
        vqmovun_s16(vaddq_s16(vrshrq_n_s16(v, 8), vdupq_n_s16(128)))
    }

    /// Converts the first `w` pixels of two BGRx rows; returns the number of pixels done (a
    /// multiple of 16) so the scalar tail can finish the rest.
    pub unsafe fn row_pair(
        s0: *const u8,
        s1: *const u8,
        y0: *mut u8,
        y1: *mut u8,
        c: *mut u8,
        w: usize,
    ) -> usize {
        let mut i = 0usize;
        while i + 16 <= w {
            let a = vld4q_u8(s0.add(i * 4));
            let b = vld4q_u8(s1.add(i * 4));
            vst1q_u8(y0.add(i), luma16(a));
            vst1q_u8(y1.add(i), luma16(b));
            let bv = avg2x2(a.0, b.0);
            let gv = avg2x2(a.1, b.1);
            let rv = avg2x2(a.2, b.2);
            let cv = uint8x8x2_t(
                chroma8(rv, -29, gv, -99, bv, 128),
                chroma8(rv, 128, gv, -116, bv, -12),
            );
            vst2_u8(c.add(i), cv);
            i += 16;
        }
        i
    }
}

/// Converts a BGRx image (`src` with row stride `sstride`) to NV12 planes `y` and `uv` (stride
/// `ystride`), processing two rows at a time. Odd heights duplicate the last row; the width is
/// rounded down to even.
pub fn bgrx_to_nv12(
    src: &[u8],
    sstride: usize,
    y: &mut [u8],
    uv: &mut [u8],
    ystride: usize,
    w: usize,
    h: usize,
) {
    let w = w & !1;
    let mut row = 0usize;
    while row < h {
        let row0_src = row * sstride;
        let row1_src = if row + 1 < h {
            (row + 1) * sstride
        } else {
            row0_src
        };
        let row0_y = row * ystride;
        let row1_y = if row + 1 < h {
            (row + 1) * ystride
        } else {
            row0_y
        };
        let chroma_row = (row / 2) * ystride;

        let s0 = &src[row0_src..row0_src + w * 4];
        let s1 = &src[row1_src..row1_src + w * 4];

        // NEON handles the leading 16-pixel blocks; the scalar path finishes the tail (and all
        // pixels on non-aarch64).
        #[cfg(target_arch = "aarch64")]
        let done = unsafe {
            neon::row_pair(
                s0.as_ptr(),
                s1.as_ptr(),
                y.as_mut_ptr().add(row0_y),
                y.as_mut_ptr().add(row1_y),
                uv.as_mut_ptr().add(chroma_row),
                w,
            )
        };
        #[cfg(not(target_arch = "aarch64"))]
        let done = 0usize;

        if row + 1 < h {
            let (first, second) = y.split_at_mut(row1_y);
            nv12_scalar(
                s0,
                s1,
                &mut first[row0_y..row0_y + w],
                &mut second[..w],
                &mut uv[chroma_row..chroma_row + w],
                done,
                w,
            );
        } else {
            let mut scratch = vec![0u8; w];
            nv12_scalar(
                s0,
                s1,
                &mut y[row0_y..row0_y + w],
                &mut scratch,
                &mut uv[chroma_row..chroma_row + w],
                done,
                w,
            );
        }
        row += 2;
    }
}

/// C-callable entry point for `bridge.c`.
#[no_mangle]
pub unsafe extern "C" fn q1sc_bgrx_to_nv12(
    src: *const u8,
    sstride: i32,
    y: *mut u8,
    uv: *mut u8,
    ystride: i32,
    w: i32,
    h: i32,
) {
    if src.is_null()
        || y.is_null()
        || uv.is_null()
        || sstride <= 0
        || ystride <= 0
        || w <= 0
        || h <= 0
    {
        return;
    }
    let (sstride, ystride, w, h) = (sstride as usize, ystride as usize, w as usize, h as usize);
    let src_slice = std::slice::from_raw_parts(src, sstride * h);
    let y_slice = std::slice::from_raw_parts_mut(y, ystride * h);
    let uv_slice = std::slice::from_raw_parts_mut(uv, ystride * h.div_ceil(2));
    bgrx_to_nv12(src_slice, sstride, y_slice, uv_slice, ystride, w, h);
}

/// Alpha-blend a premultiplied ARGB XFixes cursor into a BGRx image buffer.
pub fn blend_cursor(
    img: &mut [u8],
    stride: usize,
    img_w: i32,
    img_h: i32,
    pixels: &[libc::c_ulong],
    cw: i32,
    ch: i32,
    x0: i32,
    y0: i32,
) {
    for row in 0..ch {
        let y = y0 + row;
        if y < 0 || y >= img_h {
            continue;
        }
        let row_offset = y as usize * stride;
        for col in 0..cw {
            let x = x0 + col;
            if x < 0 || x >= img_w {
                continue;
            }
            let pixel = pixels[(row * cw + col) as usize] as u64;
            let alpha = ((pixel >> 24) & 0xff) as u32;
            if alpha == 0 {
                continue;
            }
            // Premultiplied source; the destination is attenuated by (255 - alpha).
            let inverse = 255 - alpha;
            let offset = row_offset + x as usize * 4;
            img[offset] =
                ((pixel & 0xff) as u32 + (img[offset] as u32 * inverse) / 255).min(255) as u8;
            img[offset + 1] = (((pixel >> 8) & 0xff) as u32
                + (img[offset + 1] as u32 * inverse) / 255)
                .min(255) as u8;
            img[offset + 2] = (((pixel >> 16) & 0xff) as u32
                + (img[offset + 2] as u32 * inverse) / 255)
                .min(255) as u8;
        }
    }
}

/// C-callable entry point for `bridge.c`.
#[no_mangle]
pub unsafe extern "C" fn q1sc_blend_cursor(
    img: *mut u8,
    stride: i32,
    img_w: i32,
    img_h: i32,
    pixels: *const libc::c_ulong,
    cw: i32,
    ch: i32,
    x0: i32,
    y0: i32,
) {
    if img.is_null()
        || pixels.is_null()
        || stride <= 0
        || img_w <= 0
        || img_h <= 0
        || cw <= 0
        || ch <= 0
    {
        return;
    }
    let img_slice = std::slice::from_raw_parts_mut(img, stride as usize * img_h as usize);
    let pix_slice = std::slice::from_raw_parts(pixels, (cw * ch) as usize);
    blend_cursor(
        img_slice,
        stride as usize,
        img_w,
        img_h,
        pix_slice,
        cw,
        ch,
        x0,
        y0,
    );
}

// --- Portal session state & D-Bus interfaces ---

/// One ScreenCast portal session: selected cursor mode, PipeWire stream parameters and native
/// handle returned by `bridge.c`.
struct SessionData {
    cursor_mode: u32,
    width: i32,
    height: i32,
    node_id: u32,
    pw_handle: *mut c_void,
}

// SAFETY: `pw_handle` is only touched while holding the `State` mutex; `bridge.c` uses its own
// PipeWire thread-loop lock internally.
unsafe impl Send for SessionData {}

impl SessionData {
    fn new() -> Self {
        Self {
            cursor_mode: DEFAULT_CURSOR_MODE,
            width: 0,
            height: 0,
            node_id: SPA_ID_INVALID,
            pw_handle: std::ptr::null_mut(),
        }
    }

    /// Stops the PipeWire stream (if any) and forgets the node id.
    fn stop(&mut self) {
        if !self.pw_handle.is_null() {
            unsafe { q1sc_pw_stop(self.pw_handle) };
            self.pw_handle = std::ptr::null_mut();
        }
        self.node_id = SPA_ID_INVALID;
    }
}

impl Drop for SessionData {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Portal session table keyed by D-Bus object path.
#[derive(Default)]
struct State {
    sessions: HashMap<String, SessionData>,
}

impl State {
    /// Creates a session for a non-flatpak client (empty `app_id`); refuses duplicates.
    fn create_session(&mut self, path: &str, app_id: &str) -> bool {
        if !app_id.is_empty() || self.sessions.contains_key(path) {
            return false;
        }
        self.sessions.insert(path.to_string(), SessionData::new());
        true
    }

    /// Stores an optional cursor mode and returns the active one.
    fn select_sources(&mut self, path: &str, cursor_mode: Option<u32>) -> Option<u32> {
        let session = self.sessions.get_mut(path)?;
        if let Some(mode) = cursor_mode {
            session.cursor_mode = mode;
        }
        Some(session.cursor_mode)
    }

    /// Starts the PipeWire capture on first call and returns `(node_id, width, height)`.
    fn start_session(&mut self, path: &str) -> Option<(u32, i32, i32)> {
        let session = self.sessions.get_mut(path)?;
        if session.pw_handle.is_null() {
            let (mut width, mut height, mut node) = (0i32, 0i32, SPA_ID_INVALID);
            let handle =
                unsafe { q1sc_pw_start(session.cursor_mode, &mut width, &mut height, &mut node) };
            if handle.is_null() || node == SPA_ID_INVALID {
                return None;
            }
            session.pw_handle = handle;
            session.width = width;
            session.height = height;
            session.node_id = node;
        }
        Some((session.node_id, session.width, session.height))
    }

    /// Removes a session; true if it existed.
    fn close_session(&mut self, path: &str) -> bool {
        self.sessions.remove(path).is_some()
    }
}

/// D-Bus `org.freedesktop.impl.portal.Session` object for one session path.
struct SessionIface {
    path: String,
    state: Arc<Mutex<State>>,
}

#[interface(name = "org.freedesktop.impl.portal.Session")]
impl SessionIface {
    /// Handles `Close`: drops the native stream and removes this D-Bus object.
    fn close(&self, #[zbus(object_server)] server: &zbus::ObjectServer) {
        eprintln!("q1screencast: session {} closed", self.path);
        self.state.lock().unwrap().close_session(&self.path);
        if let Ok(path) = ObjectPath::try_from(self.path.as_str()) {
            let _ = zbus::block_on(server.remove::<SessionIface, _>(path));
        }
    }
}

/// D-Bus `org.freedesktop.impl.portal.ScreenCast` implementation.
struct ScreenCastIface {
    state: Arc<Mutex<State>>,
}

/// Extracts an optional `u32` option from a D-Bus options dictionary.
fn opt_u32(opts: &HashMap<String, OwnedValue>, key: &str) -> Option<u32> {
    opts.get(key).and_then(|value| u32::try_from(value).ok())
}

#[interface(name = "org.freedesktop.impl.portal.ScreenCast")]
impl ScreenCastIface {
    #[zbus(property)]
    fn available_source_types(&self) -> u32 {
        1 // monitor
    }

    #[zbus(property)]
    fn available_cursor_modes(&self) -> u32 {
        1 | 2 | 4 // hidden | embedded | metadata (drawn in too)
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        5
    }

    fn create_session(
        &self,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        app_id: String,
        _options: HashMap<String, OwnedValue>,
        #[zbus(object_server)] server: &zbus::ObjectServer,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let path = session_handle.as_str().to_string();
        let created = self.state.lock().unwrap().create_session(&path, &app_id);
        if !created {
            eprintln!("q1screencast: refused a session for \"{app_id}\"");
            return (2, HashMap::new());
        }
        let iface = SessionIface {
            path: path.clone(),
            state: Arc::clone(&self.state),
        };
        if zbus::block_on(server.at(session_handle, iface)).is_err() {
            self.state.lock().unwrap().close_session(&path);
            return (2, HashMap::new());
        }
        eprintln!("q1screencast: session {path}");
        let mut response = HashMap::new();
        if let Ok(value) = OwnedValue::try_from(Value::from(path)) {
            response.insert("session_id".into(), value);
        }
        (0, response)
    }

    fn select_sources(
        &self,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        _app_id: String,
        options: HashMap<String, OwnedValue>,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let cursor_mode = opt_u32(&options, "cursor_mode");
        let persist_mode = opt_u32(&options, "persist_mode").unwrap_or(0);
        let Some(active_cursor_mode) = self
            .state
            .lock()
            .unwrap()
            .select_sources(session_handle.as_str(), cursor_mode)
        else {
            return (2, HashMap::new());
        };
        eprintln!(
            "q1screencast: sources: cursor mode {active_cursor_mode}, persist mode {persist_mode}"
        );
        (0, HashMap::new())
    }

    fn start(
        &self,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        _app_id: String,
        _parent_window: String,
        _options: HashMap<String, OwnedValue>,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let Some((node, width, height)) = self
            .state
            .lock()
            .unwrap()
            .start_session(session_handle.as_str())
        else {
            return (2, HashMap::new());
        };

        // One monitor stream covering the whole frame at the PipeWire node the bridge opened.
        let mut properties: HashMap<String, Value<'_>> = HashMap::new();
        properties.insert("source_type".into(), Value::U32(1));
        properties.insert("id".into(), Value::from("0"));
        properties.insert("position".into(), Value::from((0i32, 0i32)));
        properties.insert("size".into(), Value::from((width, height)));

        let stream_entry = Structure::from((node, properties));
        let mut streams = zbus::zvariant::Array::new(stream_entry.signature());
        let _ = streams.append(Value::Structure(stream_entry));
        let restore_data = Structure::from(("quest1", 1u32, Value::from("screen")));

        let mut response = HashMap::new();
        if let Ok(value) = OwnedValue::try_from(Value::Array(streams)) {
            response.insert("streams".into(), value);
        }
        response.insert("persist_mode".into(), OwnedValue::from(2u32));
        if let Ok(value) = OwnedValue::try_from(Value::from(restore_data)) {
            response.insert("restore_data".into(), value);
        }
        (0, response)
    }
}

/// C-callable entry point for `bridge.c`: exports the portal interfaces on the session bus and
/// parks forever. Returns only on setup failure (1).
#[no_mangle]
pub extern "C" fn q1sc_run() -> i32 {
    let state = Arc::new(Mutex::new(State::default()));
    let conn = match Connection::session() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("q1screencast: no session bus: {e}");
            return 1;
        }
    };
    if let Err(e) = conn.object_server().at(
        OBJ_PATH,
        ScreenCastIface {
            state: Arc::clone(&state),
        },
    ) {
        eprintln!("q1screencast: cannot export {OBJ_PATH}: {e}");
        return 1;
    }
    if let Err(e) = conn.request_name(BUS_NAME) {
        eprintln!("q1screencast: cannot serve {BUS_NAME}: {e}");
        return 1;
    }
    loop {
        std::thread::park();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_policy_refuses_flatpak_and_duplicates() {
        let mut st = State::default();
        assert!(!st.create_session("/s/1", "org.chromium.Chromium"));
        assert!(st.create_session("/s/1", ""));
        assert!(!st.create_session("/s/1", ""));
        assert_eq!(st.select_sources("/s/1", Some(1)), Some(1));
        assert_eq!(st.start_session("/s/1"), Some((42, 1280, 720)));
        assert!(st.close_session("/s/1"));
        assert!(!st.close_session("/s/1"));
    }

    #[test]
    fn nv12_bt709_black_white_and_primaries() {
        // 18x2 BGRx image (exercises both 16-pixel SIMD block and 2-pixel scalar tail).
        let (w, h) = (18usize, 2usize);
        let mut src = vec![0u8; w * h * 4];
        let mut y = vec![0u8; w * h];
        let mut uv = vec![0u8; w * (h / 2)];

        // Black -> Y=0, U=128, V=128
        bgrx_to_nv12(&src, w * 4, &mut y, &mut uv, w, w, h);
        assert!(y.iter().all(|&v| v == 0));
        assert!(uv.iter().all(|&v| v == 128));

        // White (B=255, G=255, R=255) -> Y=255, U=128, V=128
        for px in src.chunks_exact_mut(4) {
            px[0] = 255;
            px[1] = 255;
            px[2] = 255;
        }
        bgrx_to_nv12(&src, w * 4, &mut y, &mut uv, w, w, h);
        assert!(y.iter().all(|&v| v == 255));
        assert!(uv.iter().all(|&v| v == 128));

        // Pure Red (B=0, G=0, R=255) -> Y ~ 54, U < 128, V ~ 255
        for px in src.chunks_exact_mut(4) {
            px[0] = 0;
            px[1] = 0;
            px[2] = 255;
        }
        bgrx_to_nv12(&src, w * 4, &mut y, &mut uv, w, w, h);
        assert!(y.iter().all(|&v| (53..=55).contains(&v)));
        assert!(uv.chunks_exact(2).all(|p| p[0] < 105 && p[1] >= 254));
    }

    #[test]
    fn cursor_alpha_blending_and_clipping() {
        let mut img = vec![100u8; 4 * 4 * 4]; // 4x4 BGRx filled with (100,100,100)
                                              // 2x2 cursor: top-left opaque red, top-right transparent, bottom-left 50% premultiplied blue
        let cursor: [libc::c_ulong; 4] = [
            0xffff_0000, // a=255, r=255, g=0, b=0
            0x0000_0000, // transparent
            0x8000_0080, // a=128, b=128 (premultiplied)
            0xffff_ffff, // opaque white
        ];
        // Place at (-1, 0) so column 0 is clipped and column 1 lands at x=0.
        blend_cursor(&mut img, 16, 4, 4, &cursor, 2, 2, -1, 0);
        // (0, 0) had transparent pixel -> unchanged (100,100,100)
        assert_eq!(&img[0..3], &[100, 100, 100]);
        // (0, 1) had opaque white -> (255,255,255)
        assert_eq!(&img[16..19], &[255, 255, 255]);
        // Place at (1, 1) so (1,1) gets opaque red -> BGR = (0,0,255)
        blend_cursor(&mut img, 16, 4, 4, &cursor, 2, 2, 1, 1);
        let off = 16 + 4;
        assert_eq!(&img[off..off + 3], &[0, 0, 255]);
    }
}
