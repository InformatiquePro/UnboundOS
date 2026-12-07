"""Print the transfer phases that the local USB/Flash model observes."""

from __future__ import annotations

from model import ACK_RECEIVED, APP, APP_START, KernelTransfer, NorFlash, host_packets, send_from_host
from test_transfer import demo_app


def main() -> None:
    payload = demo_app()
    packets = host_packets(APP, APP_START, payload)
    print(f"payload             : {len(payload)} octets")
    print(f"USB packets         : {len(packets)}")
    print(f"packet 1            : {len(packets[0].data)} octets = 9 header + {len(packets[0].data) - 9} data")
    print(f"packet 2            : {len(packets[1].data)} octets")
    print(f"last packet         : {len(packets[-1].data)} octets")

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
    print(f"erase operations    : {sum(phase.name == 'erase' for phase in flash.trace)}")
    print(f"page operations     : {len(program) // 2}")
    print(f"program commands    : 0x{commands[0]:02x}, 0x{commands[1]:02x} per operation")
    print("diagnosis           : USB framing completes; Flash runs once per 256-byte page")


if __name__ == "__main__":
    main()
