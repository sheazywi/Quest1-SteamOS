//! ARM64 Image handoff shared by the host packer and the loader running after ABL.
//! All ranges are half-open. Only the firmware supplies addresses.
#![no_std]
#![forbid(unsafe_code)]

pub mod menu;

pub const PREFIX: u64 = 2 * 1024 * 1024;
pub const STACK: u64 = 16 * 1024;
pub const HEADER: usize = 64;
pub const FDT_HEADER: usize = 40;
pub const META: usize = HEADER + 16;
pub const TAG: &[u8; 8] = b"Q1BOOT\x01\x00";
// A conservative bound for this project's 4.4 Image. ABL still checks its actual
// space below the DTB, which depends on the ramdisk and firmware configuration.
pub const MAX_RUNTIME: u64 = 64 * 1024 * 1024;
const TEXT_OFFSET: u64 = 0x80000;
const FLAGS: u64 = 0xa; // little endian, 4 KiB pages, movable in 2 MiB steps
const PHYS_LIMIT: u64 = 1 << 48;

fn le64(bytes: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        bytes.get(offset..)?.first_chunk().copied()?,
    ))
}

/// Require the direct forward branch used by the non-EFI Quest Linux build.
/// Its destination must be backed by file bytes, even if BSS is much larger.
fn image_size(header: &[u8], file_size: u64) -> Option<u64> {
    let branch = u32::from_le_bytes(*header.first_chunk()?);
    let target = u64::from(branch & 0x03ff_ffff) * 4;
    let size = le64(header, 16)?;
    if branch >> 26 != 0b000101
        || target < HEADER as u64
        || target + 4 > file_size
        || header.get(56..60)? != b"ARM\x64"
        || le64(header, 8)? != TEXT_OFFSET
        || le64(header, 24)? != FLAGS
        || size < file_size
        || size > MAX_RUNTIME
    {
        return None;
    }
    Some(size)
}

/// Prepare the outer Image header. Neither the child Image nor its entry code changes.
pub fn prepare(loader: &mut [u8], kernel: &[u8]) -> Result<(), &'static str> {
    if loader.len() <= META
        || loader.len() as u64 > PREFIX - STACK
        || loader.get(HEADER..HEADER + 8) != Some(TAG)
        || kernel.get(HEADER..HEADER + 8) == Some(TAG)
    {
        return Err("invalid loader or already wrapped kernel");
    }
    let len = kernel.len() as u64;
    let size = image_size(kernel, len).ok_or("expected the movable, non-EFI Quest arm64 Image")?;
    let total = PREFIX + size;
    if total > MAX_RUNTIME {
        return Err("kernel plus loader exceeds the 64 MiB runtime budget");
    }
    loader[8..16].copy_from_slice(&TEXT_OFFSET.to_le_bytes());
    loader[16..24].copy_from_slice(&total.to_le_bytes());
    loader[24..32].copy_from_slice(&FLAGS.to_le_bytes());
    loader[56..60].copy_from_slice(b"ARM\x64");
    loader[HEADER + 8..META].copy_from_slice(&len.to_le_bytes());
    if image_size(loader, loader.len() as u64) != Some(total) {
        return Err("invalid loader entry");
    }
    Ok(())
}

/// Check both images and the fixed-size DTB header range before reading x0.
/// Return the first address beyond the kernel's runtime footprint, including BSS.
pub fn placement(base: u64, outer: &[u8; META], child: &[u8; HEADER], dtb: u64) -> Option<u64> {
    let size = image_size(child, le64(outer, HEADER + 8)?)?;
    let total = PREFIX + size;
    let end = base.checked_add(total)?;
    if (base % PREFIX != 0 && base % PREFIX != TEXT_OFFSET)
        || end > PHYS_LIMIT
        || &outer[HEADER..HEADER + 8] != TAG
        || image_size(outer, PREFIX) != Some(total)
        || dtb == 0
        || dtb & 7 != 0
        || dtb > PHYS_LIMIT - FDT_HEADER as u64
        || (dtb < end && dtb + FDT_HEADER as u64 > base)
    {
        return None;
    }
    Some(end)
}

/// Validate the v17 FDT envelope. ABL selects and edits the tree. We don't walk
/// properties, interpret firmware addresses in them, or make any writes to it.
pub fn handoff(base: u64, end: u64, dtb: u64, header: &[u8; FDT_HEADER]) -> Option<u64> {
    let word = |i: usize| -> Option<u64> {
        Some(u64::from(u32::from_be_bytes(
            *header.get(i..)?.first_chunk()?,
        )))
    };
    let size = word(4)?;
    let structure = word(8)?;
    let strings = word(12)?;
    let reservations = word(16)?;
    let struct_size = word(36)?;
    let limit = dtb.checked_add(size)?;
    if word(0)? != 0xd00d_feed
        || word(20)? != 17
        || word(24)? > 17
        || size > 2 * 1024 * 1024
        || limit > PHYS_LIMIT
        || (dtb < end && limit > base)
        || reservations < FDT_HEADER as u64
        || reservations & 7 != 0
        || reservations + 16 > structure
        || structure & 3 != 0
        || struct_size < 16
        || struct_size & 3 != 0
        || structure + struct_size > strings
        || strings + word(32)? > size
    {
        return None;
    }
    base.checked_add(PREFIX)
}
