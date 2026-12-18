# q1boot — the native Quest 1 bootloader

A bare-metal ARM64 loader (`aarch64-unknown-none-softfloat`, no libc, no unsafe outside
`boot.rs`) that runs **before Linux** and decides how the machine boots. It is packed by
`q1pack` around the kernel Image by `tools/build-boot.sh` (the `image-rust` step) and booted
RAM-only with `fastboot boot`.

## Boot policy

- **Every boot** currently takes the fast path: validate the image, validate the FDT, hand
  straight to the kernel. The loader performs **no MMIO on this path**.
- The menu policy (`menu.rs`) is implemented and host-tested, and its drawing/key code is
  kept in `boot.rs`, but it is not called yet. The earlier loader read the pm8998 keys over
  SPMI on the fast path and hung the headset at the Meta logo (2026-12-18). `vol_up` is now
  read from the corrected msm8998 TLMM register (WEST region, `0x1000` stride, IO offset
  `0x4`), but the pm8998 `qpnp_pon` SPMI transaction still needs a verified implementation
  before the menu can navigate with volume-down and commit with power.

The two planned menu entries are `Boot SteamOS` and `Recovery shell` (the initramfs shell,
`MODE=shell`).

## Hardware registers used

- **volume-up**: GPIO 6, active-low, TLMM/pinctrl `0x0340_0000` + WEST `0x100000` +
  `0x1000 * 6` + `0x4`, bit 0 (`pinctrl-msm8998.c`).
- **volume-down + power**: pm8998 `qpnp_pon` over SPMI (`qcom,spmi@800f000`) — not used
  until the transaction is validated on hardware.
- **menu display** (not called yet): the framebuffer ABL left live — the splash region at
  `0x9d40_0000` (fb0: 2880×1600 split, 32 bpp, stride 11520).

## Layout and constraints

- The loader owns a **2 MiB prefix**; it writes only its own stack there and never copies the
  Image. `link.ld` asserts no `.data`/`.bss`/`.got` — all state is local, so the menu loop
  keeps its selection and tick counter on the stack.
- `lib.rs` is `#![forbid(unsafe_code)]` and holds the pure policy (`menu.rs`): placement,
  handoff, and the menu decisions. Register MMIO is isolated in `boot.rs`'s `hw` module.
- The loader validates ABL's placement and the supplied FDT before branching to the kernel;
  on any failure it halts (`wfe`) rather than booting a bad Image.

## Build and test

```sh
cd src/q1boot
./build.sh <outdir>        # produces q1boot.bin (flat ARM64) + release/q1pack
cargo test --test handoff  # placement, handoff and the menu policy, on the host
```

`tests/test_q1boot.py` builds the crate and runs that suite so a loader regression fails on
the host before it reaches the headset.

## Hardware checks

- **2026-12-18**: the first headset test of the `image-rust` boot image hung at the Meta
  logo. The fast path called `hw::read_buttons()`, which polled the pm8998 over an
  unvalidated SPMI transaction (and read the wrong TLMM address), so the loader never
  reached Linux or brought up USB. Removing all MMIO from `select` and rebuilding the
  image with the crate's loader (AVB1-signed) booted
  the headset with `fastboot boot`: SSH up in ~20 s, `/proc/uptime` ~68 s, `monado` and
  `steam` active with no failed units. This confirms ABL placement, the selected Quest DTB
  and the kernel handoff on hardware; it does not exercise the menu/key code.