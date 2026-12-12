"""Executable model of the v1 theme bundle and dynamic Flash allocator."""

from __future__ import annotations

import struct
from dataclasses import dataclass

MAGIC = b"LCTH"
VERSION = 1
HEADER_SIZE = 128
SECTOR = 0x10000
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


def validate_bundle(data: bytes) -> dict[str, int | str]:
    if len(data) < HEADER_SIZE:
        raise ValueError("short header")
    magic, version, header_size, total, slot, expected, icons, flags = struct.unpack_from("<4sHHIIIHH", data)
    if magic != MAGIC or version != VERSION or header_size != HEADER_SIZE or flags != 0:
        raise ValueError("unsupported header")
    if total != len(data) or slot != rounded(total) or icons > 32:
        raise ValueError("invalid sizes")
    if HEADER_SIZE + icons * 16 > total:
        raise ValueError("icon table outside bundle")
    check = data[:16] + bytes(4) + data[20:]
    if fnv1a(check) != expected:
        raise ValueError("checksum mismatch")
    for index in range(icons):
        key, offset, width, height, length = struct.unpack_from("<IIHHI", data, HEADER_SIZE + index * 16)
        if key == 0 or width == 0 or height == 0 or length != width * height * 2:
            raise ValueError("invalid icon")
        if offset < HEADER_SIZE + icons * 16 or offset + length > total:
            raise ValueError("icon outside bundle")
    effect, trigger, count, radius, duration, color = struct.unpack_from("<BBBBHH", data, 112)
    if effect > 1 or trigger > 3 or count > 12 or radius > 48:
        raise ValueError("invalid effect")
    if effect and not 80 <= duration <= 1200:
        raise ValueError("invalid effect duration")
    name = data[24:56].split(b"\0", 1)[0].decode("utf-8")
    return {"total": total, "slot": slot, "icons": icons, "name": name, "color": color}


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
        if length <= 0 or self.reservation is not None:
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
