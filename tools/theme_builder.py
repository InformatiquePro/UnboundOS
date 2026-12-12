#!/usr/bin/env python3
"""Build a validated UnboundOS .theme bundle from a JSON manifest."""

from __future__ import annotations

import argparse
import json
import struct
from pathlib import Path

from PIL import Image, ImageOps

MAGIC = b"LCTH"
VERSION = 1
HEADER_SIZE = 128
ICON_SIZE = 24
SECTOR_SIZE = 0x10000
COLORS = ("background", "surface", "track", "text", "secondary", "accent", "focus", "ring", "focus_text")
TRIGGERS = {"focus": 1, "activate": 2, "focus_and_activate": 3}


def fail(message: str) -> ValueError:
    return ValueError(message)


def rgb565(value: str) -> int:
    if not isinstance(value, str) or len(value) != 7 or not value.startswith("#"):
        raise fail(f"invalid color {value!r}; expected #RRGGBB")
    try:
        red, green, blue = (int(value[index:index + 2], 16) for index in (1, 3, 5))
    except ValueError as error:
        raise fail(f"invalid color {value!r}") from error
    return ((red & 0xF8) << 8) | ((green & 0xFC) << 3) | (blue >> 3)


def fnv1a(data: bytes, seed: int = 0x811C9DC5) -> int:
    value = seed
    for byte in data:
        value = ((value ^ byte) * 0x01000193) & 0xFFFFFFFF
    return value


def app_hash(name: str) -> int:
    return fnv1a(name.encode("utf-8"))


def fixed_text(value: object, size: int, field: str) -> bytes:
    if not isinstance(value, str) or not value.strip():
        raise fail(f"{field} must be a non-empty string")
    encoded = value.strip().encode("utf-8")
    if len(encoded) >= size:
        raise fail(f"{field} must fit in {size - 1} UTF-8 bytes")
    return encoded + bytes(size - len(encoded))


def icon_bytes(path: Path, surface: str) -> bytes:
    if path.suffix.lower() not in {".png", ".jpg", ".jpeg"}:
        raise fail(f"{path}: icons must be PNG or JPEG")
    if not path.is_file():
        raise fail(f"missing icon: {path}")
    with Image.open(path) as source:
        source.load()
        image = ImageOps.fit(source.convert("RGBA"), (ICON_SIZE, ICON_SIZE), Image.Resampling.LANCZOS)
    background = Image.new("RGBA", image.size, surface + "ff")
    pixels = Image.alpha_composite(background, image).convert("RGB")
    output = bytearray()
    pixel_values = pixels.get_flattened_data() if hasattr(pixels, "get_flattened_data") else pixels.getdata()
    for red, green, blue in pixel_values:
        output += struct.pack("<H", ((red & 0xF8) << 8) | ((green & 0xFC) << 3) | (blue >> 3))
    return bytes(output)


def effect_bytes(raw: object) -> bytes:
    if raw is None:
        return bytes(16)
    if not isinstance(raw, dict):
        raise fail("effect must be an object")
    kind = raw.get("type", "none")
    if kind == "none":
        return bytes(16)
    if kind != "pixel_sparkle":
        raise fail("effect.type must be none or pixel_sparkle")
    trigger = TRIGGERS.get(raw.get("trigger"))
    if trigger is None:
        raise fail("effect.trigger must be focus, activate, or focus_and_activate")
    count = raw.get("count", 6)
    duration = raw.get("duration_ms", 400)
    radius = raw.get("radius", 16)
    if not isinstance(count, int) or not 1 <= count <= 12:
        raise fail("effect.count must be between 1 and 12")
    if not isinstance(duration, int) or not 80 <= duration <= 1200:
        raise fail("effect.duration_ms must be between 80 and 1200")
    if not isinstance(radius, int) or not 2 <= radius <= 48:
        raise fail("effect.radius must be between 2 and 48")
    return struct.pack("<BBBBHHII", 1, trigger, count, radius, duration, rgb565(raw.get("color", "#ffffff")), 0, 0)


def build(manifest_path: Path, output_path: Path | None = None) -> Path:
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if not isinstance(manifest, dict) or manifest.get("schema") != VERSION:
        raise fail("main.json must be an object with schema 1")
    theme_id = manifest.get("id")
    if not isinstance(theme_id, str) or not theme_id or any(
        character not in "abcdefghijklmnopqrstuvwxyz0123456789-_" for character in theme_id
    ):
        raise fail("id must use lowercase letters, digits, hyphens, or underscores")
    colors = manifest.get("colors")
    if not isinstance(colors, dict):
        raise fail("colors must be an object")
    palette = [rgb565(colors.get(name)) for name in COLORS]
    icons = manifest.get("icons", {})
    if not isinstance(icons, dict) or len(icons) > 32:
        raise fail("icons must be an object containing at most 32 entries")
    records: list[tuple[int, bytes]] = []
    for name, relative in icons.items():
        if not isinstance(name, str) or not isinstance(relative, str):
            raise fail("icon names and paths must be strings")
        records.append((app_hash(name), icon_bytes(manifest_path.parent / relative, colors["surface"])))
    if len({key for key, _ in records}) != len(records):
        raise fail("two icon names have the same hash")
    table_size = len(records) * 16
    data_offset = HEADER_SIZE + table_size
    table = bytearray()
    payload = bytearray()
    for key, pixels in sorted(records):
        offset = data_offset + len(payload)
        table += struct.pack("<IIHHI", key, offset, ICON_SIZE, ICON_SIZE, len(pixels))
        payload += pixels
    total_size = HEADER_SIZE + len(table) + len(payload)
    slot_size = (total_size + SECTOR_SIZE - 1) // SECTOR_SIZE * SECTOR_SIZE
    header = bytearray(HEADER_SIZE)
    struct.pack_into("<4sHHIIIHH", header, 0, MAGIC, VERSION, HEADER_SIZE, total_size, slot_size, 0, len(records), 0)
    header[24:56] = fixed_text(manifest.get("name"), 32, "name")
    header[56:88] = fixed_text(manifest.get("author"), 32, "author")
    struct.pack_into("<9H", header, 88, *palette)
    header[112:128] = effect_bytes(manifest.get("effect"))
    bundle = header + table + payload
    checksum_data = bundle[:16] + bytes(4) + bundle[20:]
    struct.pack_into("<I", bundle, 16, fnv1a(checksum_data))
    destination = output_path or manifest_path.with_name(f"{theme_id}.theme")
    destination.write_bytes(bundle)
    return destination


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("-o", "--output", type=Path)
    args = parser.parse_args()
    destination = build(args.manifest, args.output)
    print(f"Built {destination} ({destination.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
