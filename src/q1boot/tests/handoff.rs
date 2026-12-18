//! Quest 1 loader: image placement, DTB handoff, and the menu-driven boot policy.
//! Host-side (no headset): the same pure code the bare-metal loader ships, exercised
//! on a real constructed Image so a regression fails here before it reaches the device.
use q1boot::menu::{
    Buttons, Choice, MENU_ITEMS, MENU_TIMEOUT_TICKS, label, move_selection, opens_menu, step,
};
use q1boot::{
    handoff, placement, prepare, FDT_HEADER, HEADER, META, PREFIX, STACK, TAG,
};

const TEXT_OFFSET: u64 = 0x80000;
const FLAGS: u64 = 0xa;

/// A valid non-EFI movable arm64 Image header inside `out`, sized `file`.
fn write_kernel_header(out: &mut [u8], _file: usize, size: u64) {
    // forward branch over the header: opcode 0b000101, imm26 so the target sits at HEADER.
    let imm = (HEADER as u32) / 4;
    out[0..4].copy_from_slice(&((0b000101u32 << 26) | imm).to_le_bytes());
    out[8..16].copy_from_slice(&TEXT_OFFSET.to_le_bytes());
    out[16..24].copy_from_slice(&size.to_le_bytes());
    out[24..32].copy_from_slice(&FLAGS.to_le_bytes());
    out[56..60].copy_from_slice(b"ARM\x64");
}

/// Build a wrapped loader (outer) + child kernel pair at a real placement, mirroring
/// pack.rs: the loader file (with its own entry branch) is prepared, then sized to the prefix.
fn build() -> (Vec<u8>, Vec<u8>, u64) {
    let file = 128usize;
    let mut kernel = vec![0u8; file];
    write_kernel_header(&mut kernel, file, file as u64);

    // The loader file: a forward branch over its own header, plus the Q1BOOT tag slot.
    let mut loader = vec![0u8; 2048];
    loader[0..4].copy_from_slice(&((0b000101u32 << 26) | ((HEADER as u32) / 4)).to_le_bytes());
    loader[HEADER..HEADER + 8].copy_from_slice(TAG);
    prepare(&mut loader, &kernel).expect("prepare");
    loader.resize(PREFIX as usize, 0);
    // DDR base 0x80000000 + TEXT_OFFSET: base % PREFIX == TEXT_OFFSET, the placement the
    // loader requires.
    (loader, kernel, 0x8008_0000)
}

/// A valid v17 FDT header.
fn fdt_header() -> [u8; FDT_HEADER] {
    let mut h = [0u8; FDT_HEADER];
    let put = |h: &mut [u8; FDT_HEADER], off: usize, val: u32| {
        h[off..off + 4].copy_from_slice(&val.to_be_bytes());
    };
    put(&mut h, 0, 0xd00d_feed); // magic
    put(&mut h, 4, 1024); // totalsize
    put(&mut h, 8, 64); // off_dt_struct
    put(&mut h, 12, 512); // off_dt_strings
    put(&mut h, 16, 40); // off_mem_rsvmap
    put(&mut h, 20, 17); // version
    put(&mut h, 24, 16); // last_comp_version
    put(&mut h, 32, 64); // size_dt_strings
    put(&mut h, 36, 448); // size_dt_struct
    h
}

#[test]
fn placement_and_handoff_reach_the_kernel() {
    let (loader, kernel, base) = build();
    let outer: &[u8; META] = loader[..META].try_into().unwrap();
    let child: &[u8; HEADER] = kernel[..HEADER].try_into().unwrap();
    let dtb = base + 0x400_0000; // clear of the runtime footprint

    let end = placement(base, outer, child, dtb).expect("placement");
    assert_eq!(end, base + PREFIX + kernel.len() as u64);

    let entry = handoff(base, end, dtb, &fdt_header()).expect("handoff");
    assert_eq!(entry, base + PREFIX); // the kernel starts right after the loader prefix
}

#[test]
fn placement_rejects_a_dtb_overlapping_the_image() {
    let (loader, kernel, base) = build();
    let outer: &[u8; META] = loader[..META].try_into().unwrap();
    let child: &[u8; HEADER] = kernel[..HEADER].try_into().unwrap();
    let dtb = base + 0x10_0000; // inside the footprint -> overlap
    assert!(placement(base, outer, child, dtb).is_none());
}

// ---- the menu-driven boot policy ----

#[test]
fn no_volume_buttons_take_the_fast_path() {
    assert!(!opens_menu(&Buttons::NONE));
    assert!(!opens_menu(&Buttons { power: true, ..Buttons::NONE }));
}

#[test]
fn any_volume_button_opens_the_menu() {
    assert!(opens_menu(&Buttons { vol_up: true, ..Buttons::NONE }));
    assert!(opens_menu(&Buttons { vol_down: true, ..Buttons::NONE }));
}

#[test]
fn volume_keys_navigate_and_wrap() {
    assert_eq!(move_selection(0, true), 1);
    assert_eq!(move_selection(1, true), 0); // wraps down
    assert_eq!(move_selection(0, false), MENU_ITEMS - 1); // wraps up
    assert_eq!(move_selection(1, false), 0);
}

#[test]
fn power_key_commits_the_highlighted_choice() {
    let (_, commit) = step(0, &Buttons { power: true, ..Buttons::NONE }, 0);
    assert_eq!(commit, Some(Choice::Start));
    let (_, commit) = step(1, &Buttons { power: true, ..Buttons::NONE }, 0);
    assert_eq!(commit, Some(Choice::Shell));
}

#[test]
fn ten_second_wait_auto_starts_the_highlighted_choice() {
    let (_, commit) = step(0, &Buttons::NONE, MENU_TIMEOUT_TICKS);
    assert_eq!(commit, Some(Choice::Start));
    let (_, commit) = step(1, &Buttons::NONE, MENU_TIMEOUT_TICKS);
    assert_eq!(commit, Some(Choice::Shell));
    // one tick before the wait, nothing commits yet
    let (_, commit) = step(0, &Buttons::NONE, MENU_TIMEOUT_TICKS - 1);
    assert_eq!(commit, None);
}

#[test]
fn labels_match_the_choices() {
    assert_eq!(label(0), "Boot SteamOS");
    assert_eq!(label(1), "Recovery shell");
}

#[test]
fn stack_fits_below_the_prefix() {
    assert!(STACK < PREFIX);
}