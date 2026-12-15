"""Executable model of LCTH themes and the dynamic Flash allocator."""

from __future__ import annotations

import struct
from dataclasses import dataclass

MAGIC = b"LCTH"
VERSIONS = {1, 2, 3}
HEADER_SIZE = 128
SECTOR = 0x10000
MAX_V2 = SECTOR
MAX_V3 = 0x100000
START = 0x90210000
SETTINGS = 0x903F0000
END = 0x90800000
STATUS_OK = 0
STATUS_DENIED = 2
STATUS_THEME_PLACE = 23
STATUS_THEME_STORAGE = 24
STATUS_THEME_INVALID = 25


def fnv1a(data: bytes) -> int:
    value = 0x811C9DC5
    for byte in data:
        value = ((value ^ byte) * 0x01000193) & 0xFFFFFFFF
    return value


def rounded(size: int) -> int:
    return (size + SECTOR - 1) // SECTOR * SECTOR


def validate_script(data: bytes, hooks: tuple[int, int, int]) -> None:
    if len(data) < 52 or data[:6] != b"\x7fELF\x01\x01":
        raise ValueError("script is not ELF32")
    if struct.unpack_from("<HH", data, 16) != (1, 40):
        raise ValueError("script is not relocatable ARM")
    table = struct.unpack_from("<I", data, 32)[0]
    entry_size, count = struct.unpack_from("<HH", data, 46)
    if entry_size < 40 or count == 0 or count > 128 or table + entry_size * count > len(data):
        raise ValueError("invalid script sections")
    sections = [struct.unpack_from("<10I", data, table + entry_size * index) for index in range(count)]
    for section in sections:
        kind, flags, offset, size, link, info, stride = (
            section[1], section[2], section[4], section[5], section[6], section[7], section[9]
        )
        if kind != 8 and offset + size > len(data):
            raise ValueError("script section outside bundle")
        if flags & 1 and size:
            raise ValueError("writable script section")
        if kind == 9:
            if stride != 8 or size % stride or link >= count or info >= count:
                raise ValueError("invalid script relocations")
            symbols = sections[link]
            target = sections[info]
            if symbols[1] != 2 or symbols[9] != 16 or symbols[5] % 16:
                raise ValueError("invalid script symbols")
            for position in range(offset, offset + size, stride):
                relocation, relocation_info = struct.unpack_from("<II", data, position)
                if relocation_info & 0xFF not in {2, 3, 10, 30, 42}:
                    raise ValueError("unsupported script relocation")
                if relocation + 4 > target[5] or relocation_info >> 8 >= symbols[5] // 16:
                    raise ValueError("script relocation outside target")
    for hook in hooks:
        if hook == 0xFFFF:
            continue
        if not any(section[2] & 4 and section[4] <= hook < section[4] + section[5] for section in sections):
            raise ValueError("script hook outside executable code")


def validate_bundle(data: bytes) -> dict[str, int | str]:
    if len(data) < HEADER_SIZE:
        raise ValueError("short header")
    magic, version, header_size, total, slot, expected, icons, flags = struct.unpack_from("<4sHHIIIHH", data)
    if magic != MAGIC or version not in VERSIONS or header_size != HEADER_SIZE or flags != 0:
        raise ValueError("unsupported header")
    maximum = MAX_V3 if version == 3 else MAX_V2
    if total != len(data) or total > maximum or slot != rounded(total) or icons > 32:
        raise ValueError("invalid sizes")
    if HEADER_SIZE + icons * 16 > total:
        raise ValueError("icon table outside bundle")
    check = data[:16] + bytes(4) + data[20:]
    if fnv1a(check) != expected:
        raise ValueError("checksum mismatch")
    payload_end = HEADER_SIZE + icons * 16
    for index in range(icons):
        key, offset, width, height, length = struct.unpack_from("<IIHHI", data, HEADER_SIZE + index * 16)
        if key == 0 or width == 0 or height == 0 or length != width * height * 2:
            raise ValueError("invalid icon")
        if offset < HEADER_SIZE + icons * 16 or offset + length > total:
            raise ValueError("icon outside bundle")
        payload_end = max(payload_end, offset + length)
    color = 0
    scripts = 0
    launcher_items = 0
    if version == 1:
        effect, trigger, count, radius, duration, color = struct.unpack_from("<BBBBHH", data, 112)
        if effect > 1 or trigger > 3 or count > 12 or radius > 48:
            raise ValueError("invalid effect")
        if effect and (trigger == 0 or count == 0 or not 80 <= duration <= 1200):
            raise ValueError("invalid effect duration")
    elif version == 2:
        script_offset, script_length, on_load, on_frame, on_click, abi, reserved = struct.unpack_from(
            "<IIHHHBB", data, 112
        )
        hooks = (on_load, on_frame, on_click)
        if abi != 1 or reserved != 0:
            raise ValueError("invalid script ABI")
        if script_length == 0:
            if script_offset != 0 or any(hook != 0xFFFF for hook in hooks):
                raise ValueError("invalid empty script")
        else:
            if script_offset % 4 or script_offset < payload_end:
                raise ValueError("invalid script offset")
            if script_offset + script_length > total or all(hook == 0xFFFF for hook in hooks):
                raise ValueError("script outside bundle")
            validate_script(data[script_offset:script_offset + script_length], hooks)
            scripts = sum(hook != 0xFFFF for hook in hooks)
    else:
        launcher_offset, launcher_length, launcher_abi, reserved, padding = struct.unpack_from(
            "<IIHHI", data, 112
        )
        if launcher_abi != 1 or reserved or padding or launcher_offset < payload_end:
            raise ValueError("invalid launcher descriptor")
        if launcher_length < 32 or launcher_offset + launcher_length > total:
            raise ValueError("launcher outside bundle")
        (
            launcher_magic,
            abi,
            meta_size,
            launcher_items,
            item_size,
            launcher_flags,
            initial_focus,
            script_offset,
            script_length,
            on_load,
            on_frame,
            on_click,
            script_abi,
            script_reserved,
        ) = struct.unpack_from("<4sHHHHHHIIHHHBB", data, launcher_offset)
        if (
            launcher_magic != b"LCV3"
            or abi != 1
            or meta_size != 32
            or not 1 <= launcher_items <= 64
            or item_size != 32
            or launcher_flags & ~1
            or initial_focus >= launcher_items
            or launcher_length != meta_size + launcher_items * item_size
        ):
            raise ValueError("invalid launcher metadata")
        for index in range(launcher_items):
            item = struct.unpack_from(
                "<IIhhhh4BH6BH2B", data, launcher_offset + meta_size + index * item_size
            )
            x, y, width, height = item[2:6]
            neighbors = item[6:10]
            flags = item[10]
            background, text, radius, icon_size, font, animation = item[11:17]
            duration, amount, item_reserved = item[17:20]
            if (
                width <= 0
                or height <= 0
                or x < 0
                or y < 0
                or x + width > 320
                or y + height > 240
                or any(neighbor != 0xFF and neighbor >= launcher_items for neighbor in neighbors)
                or flags & ~0xF
                or flags & 0x3 == 0
                or (background != 0xFF and background > 8)
                or text > 8
                or radius > 64
                or not 8 <= icon_size <= 64
                or font > 2
                or animation > 2
                or duration > 1000
                or amount > 24
                or item_reserved
            ):
                raise ValueError("invalid launcher item")
        hooks = (on_load, on_frame, on_click)
        if script_abi != 1 or script_reserved:
            raise ValueError("invalid script ABI")
        if script_length == 0:
            if script_offset != 0 or any(hook != 0xFFFF for hook in hooks):
                raise ValueError("invalid empty script")
        else:
            script_last = script_offset + script_length - 1
            if (
                script_offset % 4
                or script_offset < launcher_offset + launcher_length
                or script_offset + script_length > total
                or script_length > SECTOR
                or script_offset // SECTOR != script_last // SECTOR
                or all(hook == 0xFFFF for hook in hooks)
            ):
                raise ValueError("script outside bundle")
            validate_script(data[script_offset:script_offset + script_length], hooks)
            scripts = sum(hook != 0xFFFF for hook in hooks)
    name = data[24:56].split(b"\0", 1)[0].decode("utf-8")
    return {
        "total": total,
        "slot": slot,
        "icons": icons,
        "name": name,
        "version": version,
        "scripts": scripts,
        "launcher_items": launcher_items,
        "color": color,
    }


@dataclass(frozen=True)
class Record:
    address: int
    size: int
    kind: str


class DynamicStorage:
    def __init__(self) -> None:
        self.records: list[Record] = []

    @staticmethod
    def ranges() -> tuple[tuple[int, int], tuple[int, int]]:
        return ((START, SETTINGS), (SETTINGS + SECTOR, END))

    def reserve(self, total: int) -> int | None:
        needed = rounded(total)
        for start, end in self.ranges():
            address = start
            while address + needed <= end:
                if all(address + needed <= item.address or item.address + item.size <= address for item in self.records):
                    return address
                address += SECTOR
        return None

    def install(self, address: int, total: int, kind: str) -> None:
        expected = self.reserve(total)
        if expected != address:
            raise ValueError("address was not reserved")
        self.records.append(Record(address, rounded(total), kind))

    def delete(self, address: int, kind: str) -> None:
        self.records.remove(next(record for record in self.records if record.address == address and record.kind == kind))


class ThemeProtocol:
    def __init__(self, storage: DynamicStorage) -> None:
        self.storage = storage
        self.reservation: tuple[int, int] | None = None

    def init_theme(self, length: int) -> int | None:
        if length <= 0 or length > MAX_V3 or self.reservation is not None:
            return None
        address = self.storage.reserve(length)
        if address is not None:
            self.reservation = (address, length)
        return address

    def init_theme_reply(self, length: int) -> tuple[int, int | None]:
        address = self.init_theme(length)
        return (STATUS_THEME_PLACE, address) if address is not None else (STATUS_THEME_STORAGE, None)

    def init_nwa(self, length: int) -> int | None:
        """NWA and theme reservations are mutually exclusive."""
        if length <= 0 or self.reservation is not None:
            return None
        address = self.storage.reserve(length)
        if address is not None:
            self.reservation = (address, length)
        return address

    def send_theme(self, address: int, data: bytes) -> bool:
        if self.reservation != (address, len(data)):
            return False
        try:
            validate_bundle(data)
        except ValueError:
            self.reservation = None
            return False
        self.storage.install(address, len(data), "theme")
        self.reservation = None
        return True

    def send_theme_reply(self, address: int, data: bytes) -> int:
        if self.reservation != (address, len(data)):
            return STATUS_DENIED
        return STATUS_OK if self.send_theme(address, data) else STATUS_THEME_INVALID

    def disconnect(self) -> None:
        """A reset drops the authorization; incomplete bytes are never a record."""
        self.reservation = None
