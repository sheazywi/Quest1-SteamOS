// ABL enters with the arm64 Linux boot ABI, identity addresses and MMU off.
// The loader only writes its stack in the 2 MiB prefix. No image copy, cache
// maintenance, firmware calls, display programming or storage access.
.section .text.entry, "ax"
.global _start
_start:
    b       start
    .zero   60                  // arm64 Image fields filled by q1pack
    .ascii  "Q1BOOT"
    .byte   1, 0
    .quad   0                   // length of the following Linux Image on disk
start:
    msr     daifset, #0xf
    mov     x19, x0             // preserve ABL's selected DTB across both calls
    adr     x20, _start
    add     x1, x20, #{stride}, lsl #12
    mov     sp, x1              // descending stack ends just below Linux
    mov     x0, x20
    mov     x2, x19
    bl      {check}
    cbz     x0, halt
    mov     x1, x0
    mov     x0, x20
    mov     x2, x19
    bl      {select}
    cbz     x0, halt
    mov     x4, x0
    mov     x0, x19
    mov     x1, xzr
    mov     x2, xzr
    mov     x3, xzr
    br      x4                  // Linux never returns
halt:
    wfe
    b       halt
