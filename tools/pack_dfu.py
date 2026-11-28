#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only

import struct
import sys
import zlib
from pathlib import Path

assert len(sys.argv) in (4, 8), "Usage: pack_dfu.py BOOTLOADER TABLE [KERNEL UI_LIB MATH_LIB APPS] OUTPUT"
bootloader, trampoline, *kernel, output = map(Path, sys.argv[1:])
assert bootloader.stat().st_size <= 0x7FA00
assert trampoline.stat().st_size == 13 * 4

# Slot A: 512 KiB kernel, 256 KiB UI lib, 256 KiB Math lib, then apps up to the settings log.
for path, limit in zip(kernel, (0x80000, 0x40000, 0x40000, 0x2F0000)):
    assert path.stat().st_size <= limit, f"{path} is too large"

def build_dfu(pairs, dest: Path):
    elements = b""
    for address, path in pairs:
        data = path.read_bytes()
        elements += struct.pack("<II", address, len(data)) + data
    target = struct.pack(
        "<6sBI255sII", b"Target", 0, 1, b"LibreCalc N0120", len(elements), len(pairs)
    ) + elements
    image = struct.pack("<5sBIB", b"DfuSe", 1, 11 + len(target), 1) + target
    image += struct.pack("<HHHH3sB", 0, 0xA291, 0x0483, 0x011A, b"UFD", 16)
    dest.write_bytes(image + struct.pack("<I", zlib.crc32(image) ^ 0xFFFFFFFF))

all_pairs = list(zip(
    (0x08000000, 0x0807FC00, 0x90000000, 0x90080000, 0x900C0000, 0x90100000),
    (bootloader, trampoline, *kernel),
))
build_dfu(all_pairs, output)

# Génère aussi un DFU strictement limité à la Flash externe (0x90000000+) :
# aucune écriture ni effacement possible sur la Flash interne du STM32H7 (0x08000000).
if kernel:
    ext_pairs = list(zip(
        (0x90000000, 0x90080000, 0x900C0000, 0x90100000),
        kernel,
    ))
    build_dfu(ext_pairs, output.with_name(output.stem + "-ext.dfu"))
