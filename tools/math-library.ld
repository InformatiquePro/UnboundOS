/* SPDX-License-Identifier: GPL-3.0-only */

ENTRY(LIBRECALC_MATH_TABLE)

SECTIONS
{
  .table 0x900C0000 : {
    KEEP(*(.librecalc_math_table))
    KEEP(*(.librecalc_prime_table))
    KEEP(*(.librecalc_math_keep))
  }
  .text : { *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .ARM.exidx : { *(.ARM.exidx .ARM.exidx.*) }
  .data : { *(.data .data.*) }
  .bss : { *(.bss .bss.* COMMON) }
}

ASSERT(SIZEOF(.data) + SIZEOF(.bss) == 0, "a shared library can't have mutable statics");
ASSERT(ADDR(.bss) <= 0x90100000, "the math library outgrew its 256 KiB");
