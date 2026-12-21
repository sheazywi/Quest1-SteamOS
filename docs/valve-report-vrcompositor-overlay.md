# Report for Valve: vrcompositor frees a dashboard overlay's texture twice (SteamVR 2.19.3)

Draft, 2026-12-21, for the issue #12 "Done when" item "reported to Valve". Not sent: the owner decides where and
under whose name. It holds no Valve file, only what we observed and read by disassembling our own copy.

## Summary

In SteamVR 2.19.3 (the Steam Frame's SteamOS 0.5.9, arm64, Vulkan on Adreno), `vrcompositor` releases the same
texture twice when an OpenVR client calls `IVROverlay::DestroyOverlay` on a dashboard overlay (made with
`CreateDashboardOverlay`) that the dashboard has already drawn. Afterwards it uses freed memory: it either jumps into
freed memory when the next overlay is imported, or glibc aborts it with "double free or corruption" or "corrupted size
vs. prev_size". A client that exits and leaves the overlay alone is not affected: SteamVR destroys the overlay itself
("because that process disconnected") and that path does not leave the pointer.

## What we saw

- Clients that make one dashboard overlay and destroy it at exit (SDL 3's OpenVR video driver, used by Steam's 2D
  stream client) crash `vrcompositor` at the 2nd to 5th exit in one compositor process.
- Same with a small test client (one dashboard overlay per cycle, a texture uploaded at ~30 Hz, `ShowDashboard`, then
  `DestroyOverlay`): the crash comes during the 3rd textured dashboard overlay made after others were destroyed. With
  `HideOverlay` it is refused for a dashboard overlay (`PermissionDenied`), with the overlay left to the exit there is no
  crash in 6 processes out of 6.
- A compositor that already went through a few real destroys keeps the stale pointer until it restarts.

## Where (our reading, build 2.19.3; offsets are in `vrcompositor`)

- The dashboard keeps, per overlay, a slot (set at `+0x70400`) that holds `vrcompositor`'s own mip-mapped copy of the
  overlay's picture twice when the picture has more levels than the slot's limit: a "level of detail" view (renderer
  slot 27, `ImageViewLOD`) and the texture itself in a second field.
- When the overlay goes, the per-frame release list (`+0x64dcc` to `+0x72420`) clears the slots. `ReleaseTexture`
  (renderer slot 31, `+0x2deaa0`) sets the field it was given to null only when the reference count reaches 0. The
  overlay still holds the texture at that moment (it lets go 0.1 to 3 s later), so the second field keeps the pointer.
- The next clear or set of that slot (the next overlay given the same index) releases it again, and the shared image
  behind it (`CSharedImageLinux`, deferred-release queue entry type 12) is destroyed with its tree already corrupted.

## Suggested fix

Null both fields of the slot whenever either is released (or take a reference for each field), so that a second clear is
a no-op.

## Reproduction

Any client that does, in a loop: `CreateDashboardOverlay`, set a texture, `ShowDashboard`, wait a few seconds,
`DestroyOverlay`, on a compositor that has the dashboard running. Our test client is `tools/headset-dev/ovloop.cpp`.

## What we do about it meanwhile

- Steam's stream client: `src/v4l2shim/quest1_streamovr.c` leaves the dashboard overlay to the exit.
- `q1apps` (`src/q1desktop/q1apps.cpp`): never destroys an app's overlay; it parks it and gives it to the next app.
