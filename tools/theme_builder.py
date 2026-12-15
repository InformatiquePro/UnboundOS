#!/usr/bin/env python3
"""Build a validated UnboundOS .theme bundle from a JSON manifest."""

from __future__ import annotations

import argparse
import json
import os
import struct
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageOps

MAGIC = b"LCTH"
HEADER_SIZE = 128
ICON_SIZE = 24
SECTOR_SIZE = 0x10000
MAX_BUNDLE_SIZE = 0x100000
COLORS = ("background", "surface", "track", "text", "secondary", "accent", "focus", "ring", "focus_text")
TRIGGERS = {"focus": 1, "activate": 2, "focus_and_activate": 3}
SCRIPT_HOOKS = ("on_load", "on_frame", "on_click")
SCRIPT_ABI = 1
NO_HOOK = 0xFFFF
V3_ABI = 1
V3_META_MAGIC = b"LCV3"
V3_META_SIZE = 32
V3_ITEM_SIZE = 32
V3_MAX_ITEMS = 64
V3_AUTO = 0xFF
V3_ITEM_FLAGS = {"icon": 1, "label": 2, "row": 4, "highlight": 8}
V3_ANIMATIONS = {"none": 0, "scale": 1, "lift": 2}
V3_FONTS = {"small": 0, "body": 1, "title": 2}
V3_COLOR_INDEX = {name: index for index, name in enumerate(COLORS)} | {"transparent": 0xFF}
ROOT = Path(__file__).resolve().parents[1]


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


def contained_file(folder: Path, relative: object, field: str, suffixes: set[str]) -> Path:
    if not isinstance(relative, str):
        raise fail(f"{field} must be a path string")
    path = (folder / relative).resolve()
    try:
        path.relative_to(folder.resolve())
    except ValueError as error:
        raise fail(f"{field} must stay inside the theme folder") from error
    if path.suffix.lower() not in suffixes or not path.is_file():
        raise fail(f"invalid or missing {field}: {relative}")
    return path


def icon_bytes(path: Path, surface: str, size: int = ICON_SIZE) -> bytes:
    with Image.open(path) as source:
        source.load()
        image = ImageOps.fit(source.convert("RGBA"), (size, size), Image.Resampling.LANCZOS)
    background = Image.new("RGBA", image.size, surface + "ff")
    pixels = Image.alpha_composite(background, image).convert("RGB")
    output = bytearray()
    pixel_values = pixels.get_flattened_data() if hasattr(pixels, "get_flattened_data") else pixels.getdata()
    for red, green, blue in pixel_values:
        output += struct.pack("<H", ((red & 0xF8) << 8) | ((green & 0xFC) << 3) | (blue >> 3))
    return bytes(output)


def strict_object(raw: object, field: str, allowed: set[str]) -> dict[str, object]:
    if not isinstance(raw, dict):
        raise fail(f"{field} must be an object")
    unknown = set(raw) - allowed
    if unknown:
        raise fail(f"{field} contains unknown fields: {', '.join(sorted(unknown))}")
    return raw


def launcher_rect(raw: object, field: str) -> tuple[int, int, int, int]:
    if not isinstance(raw, list) or len(raw) != 4 or any(not isinstance(value, int) for value in raw):
        raise fail(f"{field} must be [x, y, width, height]")
    x, y, width, height = raw
    if x < 0 or y < 0 or width <= 0 or height <= 0 or x + width > 320 or y + height > 240:
        raise fail(f"{field} must stay inside the 320x240 screen")
    return x, y, width, height


def launcher_color(raw: object, field: str, default: str) -> int:
    value = default if raw is None else raw
    if not isinstance(value, str) or value not in V3_COLOR_INDEX:
        raise fail(f"{field} must name a theme color or transparent")
    return V3_COLOR_INDEX[value]


def launcher_block(raw: object) -> tuple[int, int, bytes]:
    launcher = strict_object(raw, "launcher", {"status_bar", "initial", "items"})
    items = launcher.get("items")
    if not isinstance(items, list) or not 1 <= len(items) <= V3_MAX_ITEMS:
        raise fail(f"launcher.items must contain between 1 and {V3_MAX_ITEMS} entries")
    parsed: list[dict[str, object]] = []
    ids: dict[str, int] = {}
    for index, item_raw in enumerate(items):
        field = f"launcher.items[{index}]"
        item = strict_object(
            item_raw,
            field,
            {"id", "app", "launch", "rect", "navigation", "style", "animation"},
        )
        item_id = item.get("id")
        if not isinstance(item_id, str) or not item_id or item_id in ids:
            raise fail(f"{field}.id must be a unique non-empty string")
        app = item.get("app")
        if not isinstance(app, str) or not app:
            raise fail(f"{field}.app must be an app name or *")
        ids[item_id] = index
        parsed.append(item)

    initial = launcher.get("initial", parsed[0]["id"])
    if not isinstance(initial, str) or initial not in ids:
        raise fail("launcher.initial must reference an item id")
    records = bytearray()
    for index, item in enumerate(parsed):
        field = f"launcher.items[{index}]"
        app = item["app"]
        app_key = 0 if app == "*" else app_hash(app)
        launch = item.get("launch", "displayed")
        if launch == "displayed":
            launch_key = 0
        elif launch == "none":
            launch_key = 0xFFFFFFFF
        elif isinstance(launch, str) and launch:
            launch_key = app_hash(launch)
        else:
            raise fail(f"{field}.launch must be displayed, none, or an app name")
        x, y, width, height = launcher_rect(item.get("rect"), f"{field}.rect")

        navigation = strict_object(
            item.get("navigation", {}),
            f"{field}.navigation",
            {"left", "right", "up", "down"},
        )
        neighbors = []
        for direction in ("left", "right", "up", "down"):
            target = navigation.get(direction)
            if target is None or target == "auto":
                neighbors.append(V3_AUTO)
            elif isinstance(target, str) and target in ids:
                neighbors.append(ids[target])
            else:
                raise fail(f"{field}.navigation.{direction} must reference an item id or auto")

        style = strict_object(
            item.get("style", {}),
            f"{field}.style",
            {"show", "content", "background", "text", "radius", "icon_size", "font", "highlight"},
        )
        show = style.get("show", ["icon", "label"])
        if not isinstance(show, list) or any(value not in {"icon", "label"} for value in show):
            raise fail(f"{field}.style.show must contain icon and/or label")
        content = style.get("content", "column")
        if content not in {"column", "row"}:
            raise fail(f"{field}.style.content must be column or row")
        flags = sum(V3_ITEM_FLAGS[value] for value in set(show))
        flags |= V3_ITEM_FLAGS["row"] if content == "row" else 0
        highlight = style.get("highlight", True)
        if not isinstance(highlight, bool):
            raise fail(f"{field}.style.highlight must be true or false")
        flags |= V3_ITEM_FLAGS["highlight"] if highlight else 0
        radius = style.get("radius", 14)
        icon_size = style.get("icon_size", ICON_SIZE)
        font = style.get("font", "body")
        if not isinstance(radius, int) or not 0 <= radius <= 64:
            raise fail(f"{field}.style.radius must be between 0 and 64")
        if not isinstance(icon_size, int) or not 8 <= icon_size <= 64:
            raise fail(f"{field}.style.icon_size must be between 8 and 64")
        if font not in V3_FONTS:
            raise fail(f"{field}.style.font must be small, body, or title")

        animation = strict_object(
            item.get("animation", {}),
            f"{field}.animation",
            {"type", "duration_ms", "amount"},
        )
        animation_type = animation.get("type", "scale")
        duration = animation.get("duration_ms", 160)
        amount = animation.get("amount", 4)
        if animation_type not in V3_ANIMATIONS:
            raise fail(f"{field}.animation.type must be none, scale, or lift")
        if not isinstance(duration, int) or not 0 <= duration <= 1000:
            raise fail(f"{field}.animation.duration_ms must be between 0 and 1000")
        if not isinstance(amount, int) or not 0 <= amount <= 24:
            raise fail(f"{field}.animation.amount must be between 0 and 24")

        records += struct.pack(
            "<IIhhhh4BH6BH2B",
            app_key,
            launch_key,
            x,
            y,
            width,
            height,
            *neighbors,
            flags,
            launcher_color(style.get("background"), f"{field}.style.background", "surface"),
            launcher_color(style.get("text"), f"{field}.style.text", "text"),
            radius,
            icon_size,
            V3_FONTS[font],
            V3_ANIMATIONS[animation_type],
            duration,
            amount,
            0,
        )
    status_bar = launcher.get("status_bar", False)
    if not isinstance(status_bar, bool):
        raise fail("launcher.status_bar must be true or false")
    flags = 1 if status_bar else 0
    return flags, ids[initial], bytes(records)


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


def toolchain_binary(name: str) -> Path:
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    version = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(line.split(":", 1)[1].strip() for line in version.splitlines() if line.startswith("host:"))
    binary = sysroot / "lib" / "rustlib" / host / "bin" / name
    if not binary.is_file():
        raise fail(f"Rust toolchain is missing {name}")
    return binary


def script_wrapper(scripts: dict[str, Path]) -> str:
    lines = ["#![no_std]", "use core::panic::PanicInfo;", "use unbound_theme::Context;"]
    for hook, path in scripts.items():
        lines.extend([
            f"#[path = {json.dumps(path.as_posix())}]",
            f"mod {hook};",
            "#[unsafe(no_mangle)]",
            f"pub unsafe extern \"C\" fn theme_{hook}(context: *mut Context) {{",
            "    if let Some(context) = unsafe { context.as_mut() } {",
            f"        {hook}::run(context);",
            "    }",
            "}",
        ])
    lines.extend([
        "#[panic_handler]",
        "fn panic(_: &PanicInfo<'_>) -> ! { loop { core::hint::spin_loop(); } }",
    ])
    return "\n".join(lines) + "\n"


def elf_sections(data: bytes) -> list[tuple[int, ...]]:
    if len(data) < 52 or data[:6] != b"\x7fELF\x01\x01" or struct.unpack_from("<HH", data, 16) != (1, 40):
        raise fail("compiled script is not a relocatable ARM ELF32 file")
    section_offset = struct.unpack_from("<I", data, 32)[0]
    entry_size, count = struct.unpack_from("<HH", data, 46)
    if entry_size < 40 or count == 0 or section_offset + entry_size * count > len(data):
        raise fail("compiled script has an invalid section table")
    return [struct.unpack_from("<10I", data, section_offset + index * entry_size) for index in range(count)]


def validate_script_elf(data: bytes, hooks: tuple[str, ...]) -> dict[str, int]:
    sections = elf_sections(data)
    symbol_section = next((section for section in sections if section[1] == 2), None)
    if symbol_section is None or symbol_section[6] >= len(sections):
        raise fail("compiled script has no symbol table")
    strings = sections[symbol_section[6]]
    string_data = data[strings[4]:strings[4] + strings[5]]
    entries: dict[str, int] = {}
    for section in sections:
        offset, size = section[4], section[5]
        if section[1] != 8 and offset + size > len(data):
            raise fail("compiled script has a section outside the ELF file")
        if section[2] & 1 and size:
            raise fail("theme scripts cannot contain writable ELF sections; use context.state")
    for section in sections:
        offset, size = section[4], section[5]
        if section[1] == 9:
            if (
                section[9] != 8
                or size % section[9]
                or section[6] >= len(sections)
                or section[7] >= len(sections)
            ):
                raise fail("compiled script has a malformed relocation section")
            symbols = sections[section[6]]
            target = sections[section[7]]
            if symbols[1] != 2 or symbols[9] != 16 or symbols[5] % 16:
                raise fail("compiled script relocation does not use an ELF32 symbol table")
            for position in range(offset, offset + size, section[9]):
                relocation, info = struct.unpack_from("<II", data, position)
                kind = info & 0xFF
                if kind not in {2, 3, 10, 30, 42}:
                    raise fail(f"compiled script uses unsupported ARM relocation {kind}")
                if relocation + 4 > target[5] or info >> 8 >= symbols[5] // 16:
                    raise fail("compiled script has an out-of-bounds relocation")
    offset, size, stride = symbol_section[4], symbol_section[5], symbol_section[9]
    if stride < 16 or size % stride:
        raise fail("compiled script has malformed symbols")
    for position in range(offset, offset + size, stride):
        name_offset, value = struct.unpack_from("<II", data, position)
        section_index = struct.unpack_from("<H", data, position + 14)[0]
        end = string_data.find(b"\0", name_offset)
        if end < 0:
            raise fail("compiled script has an invalid symbol name")
        name = string_data[name_offset:end].decode("utf-8", "replace")
        if section_index == 0 and name:
            binding = data[position + 12] >> 4
            if binding != 2:
                raise fail(f"compiled script has unresolved symbol {name}")
        if name in {f"theme_{hook}" for hook in hooks} and section_index not in {0, 0xFFF1}:
            if section_index >= len(sections):
                raise fail(f"compiled script hook {name} has an invalid section")
            entry = sections[section_index][4] + value
            if entry >= NO_HOOK:
                raise fail(f"compiled script hook {name} is outside the 64 KiB theme slot")
            entries[name.removeprefix("theme_")] = entry
    missing = set(hooks) - entries.keys()
    if missing:
        raise fail(f"compiled script is missing hooks: {', '.join(sorted(missing))}")
    return entries


def compile_scripts(folder: Path, raw: object) -> tuple[bytes, dict[str, int]]:
    if raw is None:
        return b"", {}
    if not isinstance(raw, dict) or not raw or set(raw) - set(SCRIPT_HOOKS):
        raise fail("scripts must contain one or more of on_load, on_frame, or on_click")
    scripts = {
        hook: contained_file(folder, relative, f"scripts.{hook}", {".rs"})
        for hook, relative in raw.items()
    }
    with tempfile.TemporaryDirectory(prefix="unbound-theme-") as temporary:
        project = Path(temporary)
        (project / "src").mkdir()
        (project / "Cargo.toml").write_text(
            "[package]\nname = \"unbound-theme-script\"\nversion = \"0.0.0\"\nedition = \"2024\"\n"
            "[lib]\ncrate-type = [\"staticlib\"]\n"
            f"[dependencies]\nunbound-theme = {{ path = {json.dumps((ROOT / 'themes/sdk').as_posix())} }}\n"
            "[profile.release]\nopt-level = \"s\"\nlto = true\ncodegen-units = 1\npanic = \"abort\"\ndebug = false\n",
            encoding="utf-8",
        )
        (project / "src/lib.rs").write_text(script_wrapper(scripts), encoding="utf-8")
        environment = os.environ.copy()
        environment["RUSTUP_TOOLCHAIN"] = Path(
            subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        ).name
        environment["RUSTFLAGS"] = "-C target-cpu=cortex-m7 -C metadata=unbound_theme_script_v1"
        result = subprocess.run(
            ["cargo", "build", "--offline", "--quiet", "--release", "--target", "thumbv7em-none-eabihf"],
            cwd=project,
            env=environment,
            text=True,
            capture_output=True,
        )
        if result.returncode:
            raise fail(f"Rust theme script compilation failed:\n{result.stderr.strip()}")
        archive = project / "target/thumbv7em-none-eabihf/release/libunbound_theme_script.a"
        linked = project / "script.elf"
        compact = project / "script-stripped.elf"
        command = [str(toolchain_binary("rust-lld")), "-flavor", "gnu", "-r", "--gc-sections"]
        for hook in scripts:
            command.extend(["-u", f"theme_{hook}"])
        command.extend([str(archive), "-o", str(linked)])
        tool_environment = os.environ.copy()
        sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
        library_path = str(sysroot / "lib")
        if tool_environment.get("LD_LIBRARY_PATH"):
            library_path += os.pathsep + tool_environment["LD_LIBRARY_PATH"]
        tool_environment["LD_LIBRARY_PATH"] = library_path
        subprocess.run(command, check=True, capture_output=True, env=tool_environment)
        subprocess.run(
            [str(toolchain_binary("rust-objcopy")), "--strip-debug", str(linked), str(compact)],
            check=True,
            capture_output=True,
            env=tool_environment,
        )
        binary = compact.read_bytes()
    return binary, validate_script_elf(binary, tuple(scripts))


def build(manifest_path: Path, output_path: Path | None = None) -> Path:
    manifest_path = manifest_path.resolve()
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    schema = manifest.get("schema") if isinstance(manifest, dict) else None
    if schema not in {1, 2, 3}:
        raise fail("main.json must be an object with schema 1, 2, or 3")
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
    records: list[tuple[int, bytes, int, int]] = []
    for name, relative in icons.items():
        if not isinstance(name, str):
            raise fail("icon names must be strings")
        size = ICON_SIZE
        source = relative
        if schema == 3 and isinstance(relative, dict):
            icon = strict_object(relative, f"icon {name}", {"file", "size"})
            source = icon.get("file")
            size = icon.get("size", ICON_SIZE)
            if not isinstance(size, int) or not 8 <= size <= 64:
                raise fail(f"icon {name}.size must be between 8 and 64")
        path = contained_file(manifest_path.parent, source, f"icon {name}", {".png", ".jpg", ".jpeg"})
        records.append((app_hash(name), icon_bytes(path, colors["surface"], size), size, size))
    if len({key for key, *_ in records}) != len(records):
        raise fail("two icon names have the same hash")
    script, entries = compile_scripts(manifest_path.parent, manifest.get("scripts") if schema in {2, 3} else None)
    if schema == 1 and "scripts" in manifest:
        raise fail("Rust scripts require schema 2 or 3")
    if schema in {2, 3} and "effect" in manifest:
        raise fail(f"schema {schema} uses scripts instead of the legacy effect field")
    if schema == 3 and "launcher" not in manifest:
        raise fail("schema 3 requires a launcher object")
    if schema != 3 and "launcher" in manifest:
        raise fail("launcher requires schema 3")

    table_size = len(records) * 16
    data_offset = HEADER_SIZE + table_size
    table = bytearray()
    payload = bytearray()
    for key, pixels, width, height in sorted(records):
        offset = data_offset + len(payload)
        table += struct.pack("<IIHHI", key, offset, width, height, len(pixels))
        payload += pixels
    content = bytearray(table + payload)
    script_offset = 0
    launcher_offset = 0
    launcher_length = 0
    launcher_header_at = 0
    if schema == 3:
        launcher_flags, initial_focus, launcher_items = launcher_block(manifest["launcher"])
        content.extend(bytes((-HEADER_SIZE - len(content)) % 4))
        launcher_offset = HEADER_SIZE + len(content)
        launcher_length = V3_META_SIZE + len(launcher_items)
        launcher_header_at = len(content)
        content.extend(bytes(V3_META_SIZE))
        content.extend(launcher_items)
    if script:
        content.extend(bytes((-HEADER_SIZE - len(content)) % 4))
        script_offset = HEADER_SIZE + len(content)
        if len(script) > SECTOR_SIZE:
            raise fail(f"compiled theme script is {len(script)} bytes; scripts are limited to {SECTOR_SIZE} bytes")
        if script_offset % SECTOR_SIZE + len(script) > SECTOR_SIZE:
            content.extend(bytes(SECTOR_SIZE - script_offset % SECTOR_SIZE))
            script_offset = HEADER_SIZE + len(content)
        content.extend(script)
    hooks = [entries.get(name, NO_HOOK) for name in SCRIPT_HOOKS]
    if schema == 3:
        struct.pack_into(
            "<4sHHHHHHIIHHHBB",
            content,
            launcher_header_at,
            V3_META_MAGIC,
            V3_ABI,
            V3_META_SIZE,
            len(launcher_items) // V3_ITEM_SIZE,
            V3_ITEM_SIZE,
            launcher_flags,
            initial_focus,
            script_offset,
            len(script),
            *hooks,
            SCRIPT_ABI,
            0,
        )
    total_size = HEADER_SIZE + len(content)
    maximum = MAX_BUNDLE_SIZE if schema == 3 else SECTOR_SIZE
    if total_size > maximum:
        raise fail(f"theme is {total_size} bytes; v{schema} bundles are limited to {maximum} bytes")
    slot_size = (total_size + SECTOR_SIZE - 1) // SECTOR_SIZE * SECTOR_SIZE
    header = bytearray(HEADER_SIZE)
    struct.pack_into("<4sHHIIIHH", header, 0, MAGIC, schema, HEADER_SIZE, total_size, slot_size, 0, len(records), 0)
    header[24:56] = fixed_text(manifest.get("name"), 32, "name")
    header[56:88] = fixed_text(manifest.get("author"), 32, "author")
    struct.pack_into("<9H", header, 88, *palette)
    if schema == 1:
        header[112:128] = effect_bytes(manifest.get("effect"))
    elif schema == 2:
        struct.pack_into("<IIHHHBB", header, 112, script_offset, len(script), *hooks, SCRIPT_ABI, 0)
    else:
        struct.pack_into("<IIHHI", header, 112, launcher_offset, launcher_length, V3_ABI, 0, 0)
    bundle = header + content
    checksum_data = bundle[:16] + bytes(4) + bundle[20:]
    struct.pack_into("<I", bundle, 16, fnv1a(checksum_data))
    suffix = ".themes" if schema == 3 else ".theme"
    destination = output_path or manifest_path.with_name(f"{theme_id}{suffix}")
    destination.write_bytes(bundle)
    return destination


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("-o", "--output", type=Path)
    args = parser.parse_args()
    try:
        destination = build(args.manifest, args.output)
    except (ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    print(f"Built {destination} ({destination.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
