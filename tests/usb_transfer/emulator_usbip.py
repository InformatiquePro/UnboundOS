#!/usr/bin/env python3
"""Send the first real USB app packet to the firmware in N0120-Emulator.

This uses the emulator's USB/IP loopback directly, so it needs neither a
physical calculator nor the Linux usbip kernel module.
"""

from __future__ import annotations

import socket
import struct
import subprocess
import tempfile
import time
from pathlib import Path

from model import APP, APP_START, host_packets


ROOT = Path(__file__).parents[2]
EMULATOR = ROOT.parent / "N0120-Emulator" / "target/dist/numworks-linux-x86_64"
DFU = ROOT / "build/librecalc.dfu"
HEADER_SIZE = 48


def demo_app() -> bytes:
    data = bytearray(b"\xff" * 0x1_0000)
    data[:4] = b"LCAP"
    data[4:8] = (2).to_bytes(4, "little")
    for index in range(40, len(data)):
        data[index] = (index * 17 + 3) & 0xFF
    return bytes(data)


def put_word(buffer: bytearray, offset: int, value: int) -> None:
    buffer[offset : offset + 4] = value.to_bytes(4, "big")


def receive_exact(stream: socket.socket, length: int) -> bytes:
    data = bytearray()
    while len(data) < length:
        part = stream.recv(length - len(data))
        if not part:
            raise RuntimeError("USB/IP server closed the connection")
        data.extend(part)
    return bytes(data)


def extract_external_image(dfuse: bytes) -> bytes:
    if not dfuse.startswith(b"DfuSe"):
        raise ValueError("the firmware image is not DfuSe")
    target_start = 11
    target_length = struct.unpack_from("<I", dfuse, target_start + 6 + 1 + 4 + 255)[0]
    cursor = target_start + 274
    end = cursor + target_length
    base = 0x9000_0000
    elements: list[tuple[int, bytes]] = []
    highest = 0
    while cursor < end:
        address, length = struct.unpack_from("<II", dfuse, cursor)
        cursor += 8
        data = dfuse[cursor : cursor + length]
        cursor += length
        if address >= base:
            elements.append((address, data))
            highest = max(highest, address + length)
    image = bytearray(b"\xff" * (highest - base))
    for address, data in elements:
        image[address - base : address - base + len(data)] = data
    return bytes(image)


def management_import(stream: socket.socket) -> None:
    request = bytearray(40)
    request[0:2] = (0x0111).to_bytes(2, "big")
    request[2:4] = (0x8003).to_bytes(2, "big")
    request[8:11] = b"1-1"
    stream.sendall(request)
    reply = receive_exact(stream, 8)
    if int.from_bytes(reply[4:8], "big") != 0:
        raise RuntimeError(f"USB/IP import failed: {reply.hex()}")
    receive_exact(stream, 312)


def urb(
    stream: socket.socket,
    sequence: int,
    endpoint: int,
    input_transfer: bool,
    setup: bytes = b"\0" * 8,
    body: bytes = b"",
) -> bytes:
    if len(setup) != 8:
        raise ValueError("USB setup must be eight bytes")
    length = int.from_bytes(setup[6:8], "little") if input_transfer else len(body)
    header = bytearray(HEADER_SIZE)
    put_word(header, 0, 1)
    put_word(header, 4, sequence)
    put_word(header, 12, int(input_transfer))
    put_word(header, 16, endpoint)
    put_word(header, 24, length)
    header[40:48] = setup
    stream.sendall(header + body)
    reply = receive_exact(stream, HEADER_SIZE)
    status = int.from_bytes(reply[20:24], "big", signed=False)
    if status:
        raise RuntimeError(f"USB/IP URB {sequence} failed with {status}")
    actual = int.from_bytes(reply[24:28], "big")
    return receive_exact(stream, actual) if input_transfer else b""


def descriptor_endpoints(config: bytes) -> tuple[int, int]:
    in_endpoint = out_endpoint = None
    cursor = 0
    while cursor + 2 <= len(config):
        length, kind = config[cursor : cursor + 2]
        if length < 2 or cursor + length > len(config):
            raise RuntimeError("malformed USB configuration descriptor")
        descriptor = config[cursor : cursor + length]
        if kind == 5 and length >= 7 and descriptor[3] & 3 == 2:
            endpoint = descriptor[2] & 0x0F
            if descriptor[2] & 0x80:
                in_endpoint = endpoint
            else:
                out_endpoint = endpoint
        cursor += length
    if in_endpoint is None or out_endpoint is None:
        raise RuntimeError("bulk endpoints not found")
    return in_endpoint, out_endpoint


def main() -> int:
    required = (EMULATOR, DFU)
    missing = [str(path) for path in required if not path.exists()]
    if missing:
        print("SKIP: build the emulator and firmware first:")
        print("  make emulator")
        print("  make all")
        print("missing:", ", ".join(missing))
        return 2

    external = extract_external_image(DFU.read_bytes())
    with tempfile.NamedTemporaryFile(prefix="unboundos-ext-", suffix=".bin") as external_file:
        external_file.write(external)
        external_file.flush()
        command = [str(EMULATOR), "--usbip-serve", str(DFU), external_file.name, "3241"]
        process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            deadline = time.monotonic() + 10
            stream = None
            while time.monotonic() < deadline:
                try:
                    stream = socket.create_connection(("127.0.0.1", 3241), timeout=1)
                    break
                except OSError:
                    time.sleep(0.1)
            if stream is None:
                output = process.stderr.read() if process.stderr else ""
                raise RuntimeError(f"emulator USB/IP server did not start: {output}")
            with stream:
                stream.settimeout(12)
                try:
                    management_import(stream)
                except RuntimeError as error:
                    print("SKIP: emulator did not expose the userland USB device.")
                    print("DETAIL: the N0120 emulator is still at the bootloader menu;")
                    print("        this test needs an injected OK key before USB/IP.")
                    print(f"        {error}")
                    return 2
                sequence = 1
                config_header = urb(stream, sequence, 0, True, bytes([0x80, 6, 0, 2, 0, 0, 9, 0]))
                sequence += 1
                config_length = int.from_bytes(config_header[2:4], "little")
                config = urb(
                    stream,
                    sequence,
                    0,
                    True,
                    bytes([0x80, 6, 0, 2, 0, 0, config_length & 0xFF, config_length >> 8]),
                )
                sequence += 1
                in_endpoint, out_endpoint = descriptor_endpoints(config)
                urb(stream, sequence, 0, False, bytes([0, 9, 1, 0, 0, 0, 0, 0]))
                sequence += 1
                for request in (1, 2, 3, 4):
                    urb(stream, sequence, 0, True, bytes([0xC0, request, 0, 0, 0, 0, 64, 0]))
                    sequence += 1

                first_packet = host_packets(APP, APP_START, demo_app())[0].data
                urb(stream, sequence, out_endpoint, False, body=first_packet)
                sequence += 1
                received = urb(
                    stream,
                    sequence,
                    in_endpoint,
                    True,
                    bytes([0x80, 0, 0, 0, 0, 0, 1, 0]),
                )
                print(f"first ACK: {received.hex()} (expected 05)")
                sequence += 1
                try:
                    completion = urb(
                        stream,
                        sequence,
                        in_endpoint,
                        True,
                        bytes([0x80, 0, 0, 0, 0, 0, 1, 0]),
                    )
                    print(f"completion: {completion.hex()} (expected 00)")
                except (TimeoutError, socket.timeout) as error:
                    print("RESULT: emulator reproduces the post-ACK timeout")
                    print(f"DETAIL: {error}")
                    return 1
        finally:
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
