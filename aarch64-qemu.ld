/* aarch64-qemu.ld — Linker script for restaurant-kernel on QEMU virt machine */

ENTRY(_start)

/* QEMU's -kernel flag loads the binary at this address for aarch64 virt */
BASE_ADDRESS = 0x40200000;

SECTIONS
{
    /* Start at the load address QEMU expects */
    . = BASE_ADDRESS;

    /* Boot code must come first — entry point lives here */
    .text.boot : {
        *(.text.boot)
    }

    /* Rest of the code */
    .text : {
        *(.text .text.*)
    }

    /* Read-only data (constants, strings, etc.) */
    .rodata : ALIGN(4096) {
        *(.rodata .rodata.*)
    }

    /* Initialized data */
    .data : ALIGN(4096) {
        *(.data .data.*)
    }

    /* BSS — zero-initialized data. We zero this in boot code. */
    .bss : ALIGN(4096) {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    }

    /* Stack grows downward, so place it after BSS */
    . = ALIGN(4096);
    . = . + 0x40000; /* 256 KiB stack */
    __stack_top = .;

    /* Discard anything we don't need */
    /DISCARD/ : {
        *(.comment)
        *(.note.*)
        *(.eh_frame*)
    }
}
