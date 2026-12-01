#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Replay key presses in the N0120 emulator and compare LCD frames with goldens.

Each line of the scenario file is `name: KEY KEY ...`, using the key names of
`Key` in kernel/abi/src/syscalls.rs (case-insensitive). `wait` presses switch 7,
which LibreCalc maps to no key, to let ~0.25 s of guest time pass. The emulator saves one
frame after boot, one after each key and one after an idle period; every frame
is compared pixel by pixel with tests/visual/golden/<name>/.
"""

import argparse
import os
import re
import shutil
import struct
import subprocess
import sys
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEYS_SOURCE = ROOT / "kernel/abi/src/syscalls.rs"
SCENARIOS = ROOT / "tests/visual/scenarios.txt"
GOLDEN = ROOT / "tests/visual/golden"


def key_indices():
    source = KEYS_SOURCE.read_text()
    body = source[source.index("keys! {"):]
    body = body[: body.index("\n}")]
    keys = {
        name.lower(): int(index)
        for name, index in re.findall(r"^\s*(\w+)\s*=\s*(\d+)", body, re.M)
    }
    assert 7 not in keys.values(), "switch 7 is used by `wait`"
    keys["wait"] = 7
    return keys


def parse_scenarios(path, keys):
    scenarios = {}
    for number, line in enumerate(path.read_text().splitlines(), 1):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        name, _, sequence = line.partition(":")
        name = name.strip()
        if not re.fullmatch(r"[\w-]+", name) or name in scenarios:
            sys.exit(f"{path}:{number}: bad or duplicate scenario name {name!r}")
        indices = []
        for key in sequence.split():
            if key.lower() not in keys or keys[key.lower()] >= 54:
                sys.exit(f"{path}:{number}: unknown key {key!r}")
            indices.append(keys[key.lower()])
        scenarios[name] = indices
    return scenarios


def png_pixels(path):
    """Return (width, height, rows) for an 8-bit non-interlaced PNG."""
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path} is not a PNG")
    offset, idat = 8, b""
    while offset < len(data):
        length, kind = struct.unpack(">I4s", data[offset : offset + 8])
        chunk = data[offset + 8 : offset + 8 + length]
        if kind == b"IHDR":
            width, height, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", chunk)
        elif kind == b"IDAT":
            idat += chunk
        offset += 12 + length
    channels = {0: 1, 2: 3, 4: 2, 6: 4}[color]
    if depth != 8 or interlace:
        raise ValueError(f"{path}: unsupported PNG format")
    raw, stride, bpp = zlib.decompress(idat), width * channels, channels
    rows, previous = [], bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        kind, row = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        for x in range(stride):
            a = row[x - bpp] if x >= bpp else 0
            b, c = previous[x], previous[x - bpp] if x >= bpp else 0
            if kind == 1:
                row[x] = (row[x] + a) & 0xFF
            elif kind == 2:
                row[x] = (row[x] + b) & 0xFF
            elif kind == 3:
                row[x] = (row[x] + (a + b) // 2) & 0xFF
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                row[x] = (row[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 0xFF
        rows.append(bytes(row))
        previous = row
    return width, height, rows


def differing_pixels(actual, expected):
    aw, ah, arows = png_pixels(actual)
    ew, eh, erows = png_pixels(expected)
    if (aw, ah) != (ew, eh):
        return f"size {aw}x{ah}, expected {ew}x{eh}"
    if arows == erows:
        return None
    bpp = len(arows[0]) // aw
    count = sum(
        a[x : x + bpp] != e[x : x + bpp]
        for a, e in zip(arows, erows)
        if a != e
        for x in range(0, len(a), bpp)
    )
    return f"{count} pixels differ"


def run_scenario(emulator, firmware, external, output, keys, observe):
    shutil.rmtree(output, ignore_errors=True)
    env = dict(
        os.environ,
        N120_EXERCISE_KEYBOARD="revised",
        # Start pressing keys once the bootloader has drawn something.
        N120_EXERCISE_BOOT_LCD_WRITES="1",
        N120_EXERCISE_BOOT_INSTRUCTIONS="2000000000",
        N120_EXERCISE_OBSERVE_SECONDS=str(observe),
    )
    command = [emulator, "--exercise", firmware, external, output, *map(str, keys)]
    result = subprocess.run(command, env=env, capture_output=True, text=True)
    (output / "emulator.log").write_text(result.stdout + result.stderr)
    return result.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("names", nargs="*", help="scenarios to run (default: all)")
    parser.add_argument("--emulator", default=os.environ.get("EMULATOR"), required="EMULATOR" not in os.environ)
    parser.add_argument("--firmware", default=str(ROOT / "build/librecalc.dfu"))
    parser.add_argument("--output", default=str(ROOT / "build/visual"))
    parser.add_argument("--observe", type=int, default=3, help="guest seconds to idle after the last key")
    parser.add_argument("--update", action="store_true", help="overwrite the golden frames")
    args = parser.parse_args()

    scenarios = parse_scenarios(SCENARIOS, key_indices())
    unknown = set(args.names) - scenarios.keys()
    if unknown:
        sys.exit(f"unknown scenario(s): {', '.join(sorted(unknown))}")
    selected = {name: scenarios[name] for name in args.names or scenarios}

    output = Path(args.output)
    output.mkdir(parents=True, exist_ok=True)
    # The DFU supplies external flash, but --exercise still wants a file.
    external = output / "external-placeholder.bin"
    external.write_bytes(b"\xff")

    with ThreadPoolExecutor() as pool:
        codes = dict(zip(selected, pool.map(
            lambda item: run_scenario(args.emulator, args.firmware, external, output / item[0], item[1], args.observe),
            selected.items(),
        )))

    failed = False
    for name in selected:
        actual_dir, golden_dir = output / name, GOLDEN / name
        if codes[name]:
            print(f"FAIL {name}: emulator exited with {codes[name]}, see {actual_dir / 'emulator.log'}")
            failed = True
            continue
        frames = sorted(actual_dir.glob("*.png"))
        if args.update:
            shutil.rmtree(golden_dir, ignore_errors=True)
            golden_dir.mkdir(parents=True)
            for frame in frames:
                shutil.copy(frame, golden_dir / frame.name)
            print(f"UPDATED {name} ({len(frames)} frames)")
            continue
        if not golden_dir.is_dir():
            print(f"FAIL {name}: no goldens, run with --update after checking {actual_dir}")
            failed = True
            continue
        problems = []
        expected = {frame.name for frame in golden_dir.glob("*.png")}
        for missing in sorted(expected - {frame.name for frame in frames}):
            problems.append(f"{missing}: not produced")
        for frame in frames:
            if frame.name not in expected:
                problems.append(f"{frame.name}: no golden")
            elif difference := differing_pixels(frame, golden_dir / frame.name):
                problems.append(f"{frame.name}: {difference}")
        if problems:
            failed = True
            print(f"FAIL {name}")
            for problem in problems:
                print(f"  {problem}  ({actual_dir} vs {golden_dir})")
        else:
            print(f"ok   {name}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
