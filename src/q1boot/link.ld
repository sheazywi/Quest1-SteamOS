ENTRY(_start)
SECTIONS {
    . = 0;
    .text : { KEEP(*(.text.entry)) *(.text .text.*) }
    .rodata : { *(.rodata .rodata.*) }
    .unexpected : { *(.data .data.* .bss .bss.* .got .got.*) }
    /DISCARD/ : { *(.eh_frame* .comment .note*) }
}
ASSERT(_start == 0, "entry must be first in the arm64 Image")
ASSERT(SIZEOF(.unexpected) == 0, "q1boot cannot relocate data or clear BSS")
