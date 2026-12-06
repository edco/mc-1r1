/* Linker script for Core 0 (App1_Main replacement).
 *
 * Drop-in compatibility constraints enforced here:
 * - Loaded into SDRAM at 0x6000_0000, jumped to at 0x6000_0001 (Thumb).
 * - SDRAM_RO (0x6000_0000..0x6010_0000): .text, .rodata, and read-only load
 *   images for .itcm and .data (1 MiB).
 * - SDRAM_RW (0x6010_0000..0x602C_C000): runtime .data + .bss, strictly below
 *   g_bDispDirty (0x602C_C114), resident mc-101-boot (0x6035_65B0), and IPC
 *   pool (0x60F0_0000). Keeping Core 0 strictly below 0x6035_65B0 guarantees
 *   `reboot` can always re-enter mc-101-boot to reload both cores from SD.
 * - ITCM0 code/vectors strictly < 0x0105_0000 (below initial MSP 0x0105_0800).
 * - SRAM0 (0x2000_0000..0x2001_FF00) non-overlapping with RETAINED
 *   (0x2001_FF00..0x2002_0000) and Core 1 SRAM (0x2002_0000+).
 */

MEMORY
{
    SDRAM_RO (rx)  : ORIGIN = 0x60000000, LENGTH = 0x00100000
    SDRAM_RW (rw)  : ORIGIN = 0x60100000, LENGTH = 0x001CC000
    ITCM0    (rwx) : ORIGIN = 0x01000000, LENGTH = 0x00050000
    SRAM0    (rwx) : ORIGIN = 0x20000000, LENGTH = 0x0001FF00
    /* #848/#850 retained diagnostics block (shared::mmio::nvic::RET_BLOCK):
       SRAM0 TOP band, reserved for no-load. Survives Core 0 warm reset.
       Nothing is placed here; RET_BLOCK in nvic.rs must equal ORIGIN. */
    RETAINED (rwx) : ORIGIN = 0x2001FF00, LENGTH = 0x00000100
}

ENTRY(Reset_Handler)

SECTIONS
{
    /* Stock App0 jumps directly to 0x6000_0001 (Thumb Reset_Handler). */
    .text 0x60000000 :
    {
        KEEP(*(.text.entry))
        *(.text .text.*)
        *(.rodata .rodata.*)
        . = ALIGN(4);
    } > SDRAM_RO

    /* Vector table + ITCM code, relocated from SDRAM_RO load image to 0x0100_0000. */
    .itcm : ALIGN(4)
    {
        __sitcm = .;
        KEEP(*(.vector_table))
        *(.itcm .itcm.*)
        . = ALIGN(4);
        __eitcm = .;
    } > ITCM0 AT > SDRAM_RO
    __siitcm = LOADADDR(.itcm);

    /* Initialized writable data: VMA in SDRAM_RW, read-only LMA in SDRAM_RO
       so warm resets re-copy pristine initializers cleanly. */
    .data : ALIGN(4)
    {
        __sdata = .;
        *(.data .data.*)
        . = ALIGN(4);
        __edata = .;
    } > SDRAM_RW AT > SDRAM_RO
    __sidata = LOADADDR(.data);
    __eimage = LOADADDR(.data) + SIZEOF(.data);

    /* Zero-initialized BSS in SDRAM_RW. */
    .bss (NOLOAD) : ALIGN(4)
    {
        __sbss = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(4);
        __ebss = .;
    } > SDRAM_RW

    /DISCARD/ :
    {
        *(.ARM.exidx*)
        *(.ARM.extab*)
    }
}

ASSERT(__eitcm <= 0x01050000, "Core 0 ITCM collides with initial MSP stack (0x0105_0800)");
ASSERT(__eimage <= 0x60100000, "Core 0 load image exceeds 1 MiB (SDRAM_RO)");
ASSERT(__ebss <= 0x602CC000, "Core 0 SDRAM_RW collides with g_bDispDirty (0x602C_C114) / mc-101-boot (0x6035_65B0)");
