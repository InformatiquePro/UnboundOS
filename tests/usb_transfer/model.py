"""Small host/device/OSPI model for the UnboundOS USB app protocol.

This is deliberately independent from the embedded crates. It models the
bytes exchanged by the browser and the observable Flash phases so a protocol
failure can be separated from an OSPI failure without touching hardware.
"""

from __future__ import annotations

from dataclasses import dataclass
import struct


APP = 0x10
SCRIPT = 0x11
NWA = 0x12
NWA_PLACE = 0x13
FILES = 0x14
APP_FAST = 0x15
FILES_FAST = 0x16
ACK_RECEIVED = 5
OK = 0
UNSUPPORTED = 3
SCRIPT_INVALID = 26
SCRIPT_STORAGE = 27
INVALID = 1
DENIED = 2
HOME_START = 0x9010_0000
APP_START = 0x9079_0000
SECTOR_SIZE = 0x1_0000
PAGE_SIZE = 256
MAX_PACKET = 64
TRANSFER_BLOCK = 256
NWA_START = 0x9034_0000
NWA_END = 0x9078_0000
NWA_RECORD_SIZE = 0x100


class TransferTimeout(RuntimeError):
    """The device acknowledged an OUT packet but never completed it."""


@dataclass(frozen=True)
class Packet:
    data: bytes
    payload_offset: int


def make_header(command: int, address: int, length: int) -> bytes:
    return struct.pack("<BII", command, address, length)


def host_packets(
    command: int,
    address: int,
    payload: bytes,
    max_packet: int = MAX_PACKET,
) -> list[Packet]:
    """Reproduce the slicing in web/usb.js exactly."""

    packets: list[Packet] = []
    offset = 0
    while offset < len(payload):
        header_size = 9 if offset == 0 else 0
        payload_size = max_packet - header_size
        chunk = payload[offset : offset + payload_size]
        packet = (
            make_header(command, address, len(payload)) + chunk
            if offset == 0
            else chunk
        )
        packets.append(Packet(packet, offset))
        offset += len(chunk)
    return packets


@dataclass(frozen=True)
class FlashPhase:
    name: str
    address: int | None = None
    length: int = 0
    instruction: int | None = None


class NorFlash:
    """AT25SF641B-like model with a trace of every relevant operation."""

    def __init__(self, size: int = 0x8_0000):
        self.bytes = bytearray(b"\xff" * size)
        self.trace: list[FlashPhase] = []

    def erase_sector(self, address: int) -> None:
        self.trace.append(FlashPhase("erase", address, SECTOR_SIZE, 0xD8))
        offset = address - APP_START
        if offset < 0 or offset + SECTOR_SIZE > len(self.bytes):
            raise ValueError(f"erase outside model: {address:#x}")
        self.bytes[offset : offset + SECTOR_SIZE] = b"\xff" * SECTOR_SIZE

    def program(self, address: int, data: bytes) -> None:
        offset = 0
        while offset < len(data):
            current = address + offset
            length = min(len(data) - offset, PAGE_SIZE - current % PAGE_SIZE)
            page = data[offset : offset + length]
            self.trace.append(FlashPhase("clear-protection", current, length))
            self.trace.append(FlashPhase("write-enable", current, length, 0x06))
            # This is the sequence used by the working bootloader path and by
            # the current kernel implementation.
            self.trace.append(FlashPhase("program", current, length, 0x33))
            self.trace.append(FlashPhase("program", current, length, 0x32))
            self.trace.append(FlashPhase("check-accepted", current, length, 0x05))
            self.trace.append(FlashPhase("wait-ready", current, length, 0x05))
            target = current - APP_START
            for index, value in enumerate(page):
                self.bytes[target + index] &= value
            offset += length


class KernelTransfer:
    """Model of Transfer::begin/process_packet for SEND_APP."""

    def __init__(self, flash: NorFlash, drop_completion: bool = False):
        self.flash = flash
        self.command: int | None = None
        self.address = 0
        self.remaining = 0
        self.erased: int | None = None
        self.header_checked = False
        self.page = bytearray(PAGE_SIZE)
        self.page_len = 0
        self.drop_completion = drop_completion
        self.fast = False
        self.script_data = bytearray()
        self.scripts: dict[str, bytes] = {}

    def receive(self, packet: bytes) -> list[int]:
        if self.command is None:
            if len(packet) < 9:
                return [INVALID]
            wire_command, address, length = struct.unpack_from("<BII", packet)
            self.fast = wire_command in (APP_FAST, FILES_FAST)
            command = APP if wire_command == APP_FAST else wire_command
            end = address + length
            if command == SCRIPT:
                if address != 0 or not (1 <= length <= 32 * 1024 + 44):
                    return [INVALID]
                self.command = command
                self.address = 0
                self.remaining = length
                self.script_data.clear()
                data = packet[9:]
            elif command != APP:
                return [DENIED]
            if command == APP and (
                address < APP_START
                or address % SECTOR_SIZE
                or length != SECTOR_SIZE
                or end > address + SECTOR_SIZE
            ):
                return [INVALID]
            if command == APP:
                self.command = command
                self.address = address
                self.remaining = length
                self.header_checked = False
                self.page_len = 0
                data = packet[9:]
        else:
            data = packet

        if not data or len(data) > self.remaining:
            return [INVALID]
        if self.command == SCRIPT:
            self.script_data.extend(data)
            self.remaining -= len(data)
            if self.remaining:
                return [ACK_RECEIVED, OK]
            if len(self.script_data) < 2:
                return [SCRIPT_INVALID]
            name_len = self.script_data[0]
            name = bytes(self.script_data[1 : 1 + name_len])
            source = bytes(self.script_data[1 + name_len :])
            valid_start = name[:1].isalpha() or name[:1] == b"_"
            valid_chars = all(byte in b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-." for byte in name)
            if not (4 <= name_len <= 43) or not name.endswith(b".py") or not valid_start or not valid_chars:
                return [SCRIPT_INVALID]
            try:
                source.decode("utf-8")
            except UnicodeDecodeError:
                return [SCRIPT_INVALID]
            self.scripts[name.decode()] = source
            self.command = None
            return [ACK_RECEIVED, OK]
        if self.command == APP and not self.header_checked:
            if len(data) < 40 or data[:4] != b"LCAP":
                return [INVALID]
            if int.from_bytes(data[4:8], "little") != 2:
                return [INVALID]
            self.header_checked = True

        offset = 0
        while offset < len(data):
            copied = min(len(data) - offset, PAGE_SIZE - self.page_len)
            end = self.page_len + copied
            self.page[self.page_len:end] = data[offset : offset + copied]
            self.page_len = end
            self.address += copied
            self.remaining -= copied
            offset += copied

            if self.page_len == PAGE_SIZE or self.remaining == 0:
                page_address = self.address - self.page_len
                sector = page_address - (page_address % SECTOR_SIZE)
                if self.erased != sector:
                    self.flash.erase_sector(sector)
                    self.erased = sector
                self.flash.program(page_address, self.page[: self.page_len])
                self.page_len = 0
        if self.drop_completion and self.fast:
            return []
        if self.drop_completion:
            return [ACK_RECEIVED]
        if self.fast:
            return [OK]
        return [ACK_RECEIVED, OK]


def send_from_host(
    device: KernelTransfer,
    payload: bytes,
    fast: bool = False,
) -> list[int]:
    """Run the browser's OUT -> ACK -> completion state machine."""

    statuses: list[int] = []
    command = APP_FAST if fast else APP
    block_size = TRANSFER_BLOCK if fast else MAX_PACKET
    for packet in host_packets(command, APP_START, payload, block_size):
        response = device.receive(packet.data)
        if not response:
            raise TransferTimeout("no response after transferOut")
        statuses.append(response[0])
        if fast:
            if response[0] != OK:
                return statuses
            continue
        if response[0] != ACK_RECEIVED:
            return statuses
        if len(response) < 2:
            raise TransferTimeout("ACK received, completion status missing")
        statuses.append(response[1])
        if response[1] != OK:
            return statuses
    return statuses


class NwaPlacementModel:
    """Model the two-step NWA reservation and direct Flash stream."""

    def __init__(self):
        self.reservation: tuple[int, int] | None = None
        self.next_slot = NWA_START
        self.writes: list[tuple[int, bytes]] = []

    def place(self, length: int) -> tuple[int, int, int]:
        if length <= 0 or length > NWA_END - NWA_START:
            return (INVALID, 0, 0)
        if self.reservation is not None:
            return (16, 0, 0)
        slot = self.next_slot
        self.reservation = (slot, length)
        return (ACK_RECEIVED, NWA_PLACE, slot)

    def receive_file(self, slot: int, payload: bytes, fast: bool = False) -> list[int]:
        if self.reservation != (slot, len(payload)):
            return [DENIED]
        address = slot + NWA_RECORD_SIZE
        command = FILES_FAST if fast else FILES
        block_size = TRANSFER_BLOCK if fast else MAX_PACKET
        packets = host_packets(command, slot, payload, block_size)
        for packet in packets:
            chunk = packet.data[9:] if packet.payload_offset == 0 else packet.data
            self.writes.append((address, bytes(chunk)))
            address += len(chunk)
        self.reservation = None
        return [OK] * len(packets) if fast else [ACK_RECEIVED, OK] * len(packets)


def physical_packets(block: bytes, max_packet: int = MAX_PACKET) -> list[bytes]:
    """Split one WebUSB transfer into Full-Speed packets."""

    return [block[offset : offset + max_packet]
            for offset in range(0, len(block), max_packet)]


class FastBlockAssembler:
    """Model Protocol::poll aggregation of physical Full-Speed packets."""

    def __init__(self):
        self.block = bytearray()
        self.remaining: int | None = None

    def receive(self, packet: bytes) -> list[bytes]:
        if self.remaining is None:
            if not packet or packet[0] not in (APP_FAST, FILES_FAST):
                return [packet]
            declared = int.from_bytes(packet[5:9], "little") if len(packet) >= 9 else 0
            self.remaining = declared + 9 if declared else len(packet)

        self.block.extend(packet)
        self.remaining = max(0, self.remaining - len(packet))
        if (len(self.block) < TRANSFER_BLOCK
                and self.remaining != 0
                and len(packet) == MAX_PACKET):
            return []

        completed = bytes(self.block)
        self.block.clear()
        if self.remaining == 0:
            self.remaining = None
        return [completed]
