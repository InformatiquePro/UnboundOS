"""Print the transfer phases that the local USB/Flash model observes."""

from __future__ import annotations

from model import (
    APP,
    APP_FAST,
    APP_START,
    TRANSFER_BLOCK,
    KernelTransfer,
    NorFlash,
    host_packets,
    send_from_host,
)


def demo_app() -> bytes:
    data = bytearray(b"\xff" * 0x1_0000)
    data[:4] = b"LCAP"
    data[4:8] = (2).to_bytes(4, "little")
    for index in range(40, len(data)):
        data[index] = (index * 17 + 3) & 0xFF
    return bytes(data)


def main() -> None:
    payload = demo_app()
    packets = host_packets(APP, APP_START, payload)
    print(f"payload             : {len(payload)} octets")
    print(f"USB packets         : {len(packets)}")
    print(f"packet 1            : {len(packets[0].data)} octets = 9 header + {len(packets[0].data) - 9} data")
    print(f"packet 2            : {len(packets[1].data)} octets")
    print(f"last packet         : {len(packets[-1].data)} octets")
    fast_blocks = host_packets(APP_FAST, APP_START, payload, TRANSFER_BLOCK)
    print(f"fast logical blocks : {len(fast_blocks)} x <= {TRANSFER_BLOCK} octets")
    print(f"browser operations  : {len(packets) * 3} legacy, {len(fast_blocks) * 2} fast")

    flash = NorFlash()
    device = KernelTransfer(flash)
    first_status = device.receive(packets[0].data)
    print(f"first device status : {first_status} (5=received, 0=complete)")
    print(f"first page buffered : {device.page_len} octets")
    print("host next action    : sends packet 2; kernel waits for a 256-byte page")

    flash = NorFlash()
    statuses = send_from_host(KernelTransfer(flash), payload)
    program = [phase for phase in flash.trace if phase.name == "program"]
    commands = [phase.instruction for phase in program]
    print(f"complete statuses   : {len(statuses) // 2} x [5, 0]")
    fast_statuses = send_from_host(KernelTransfer(NorFlash()), payload, fast=True)
    print(f"fast statuses       : {len(fast_statuses)} x [0]")
    print(f"erase operations    : {sum(phase.name == 'erase' for phase in flash.trace)}")
    print(f"page operations     : {len(program) // 2}")
    print(f"program commands    : 0x{commands[0]:02x}, 0x{commands[1]:02x} per operation")
    print("diagnosis           : USB framing completes; Flash runs once per 256-byte page")


if __name__ == "__main__":
    main()
