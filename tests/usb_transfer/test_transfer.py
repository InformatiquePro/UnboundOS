from __future__ import annotations

from pathlib import Path
import unittest

from model import (
    ACK_RECEIVED,
    APP,
    APP_START,
    HOME_START,
    INVALID,
    NorFlash,
    OK,
    SCRIPT,
    UNSUPPORTED,
    KernelTransfer,
    host_packets,
    make_header,
    send_from_host,
)


def demo_app() -> bytes:
    data = bytearray(b"\xff" * 0x1_0000)
    data[:4] = b"LCAP"
    data[4:8] = (2).to_bytes(4, "little")
    for index in range(40, len(data)):
        data[index] = (index * 17 + 3) & 0xFF
    return bytes(data)


class UsbTransferTests(unittest.TestCase):
    def test_browser_packetization_is_full_speed_safe(self):
        payload = demo_app()
        packets = host_packets(APP, APP_START, payload)

        self.assertEqual(len(packets), 1025)
        self.assertEqual(len(packets[0].data), 64)
        self.assertEqual(len(packets[-1].data), 9)
        self.assertTrue(all(len(packet.data) <= 64 for packet in packets))
        self.assertEqual(
            b"".join(packet.data[9:] if index == 0 else packet.data
                     for index, packet in enumerate(packets)),
            payload,
        )

    def test_first_block_has_ack_then_flash_completion(self):
        flash = NorFlash()
        device = KernelTransfer(flash)
        first_packet = host_packets(APP, APP_START, demo_app())[0].data

        self.assertEqual(device.receive(first_packet), [ACK_RECEIVED, OK])
        self.assertEqual(flash.trace, [])
        self.assertEqual(device.page_len, 55)

    def test_page_is_programmed_only_after_buffer_is_full(self):
        payload = demo_app()
        flash = NorFlash()
        device = KernelTransfer(flash)
        packets = host_packets(APP, APP_START, payload)

        for packet in packets[:4]:
            self.assertEqual(device.receive(packet.data), [ACK_RECEIVED, OK])
        self.assertEqual(flash.trace, [])
        self.assertEqual(device.page_len, 247)

        self.assertEqual(device.receive(packets[4].data), [ACK_RECEIVED, OK])
        self.assertEqual(sum(phase.name == "erase" for phase in flash.trace), 1)
        program_phases = [phase for phase in flash.trace if phase.name == "program"]
        self.assertEqual([phase.length for phase in program_phases], [256, 256])
        self.assertEqual(device.page_len, 55)

    def test_complete_app_transfer_is_correct_and_page_buffered(self):
        payload = demo_app()
        flash = NorFlash()
        statuses = send_from_host(KernelTransfer(flash), payload)

        self.assertEqual(statuses[0:2], [ACK_RECEIVED, OK])
        self.assertEqual(statuses[-2:], [ACK_RECEIVED, OK])
        self.assertEqual(statuses.count(ACK_RECEIVED), 1025)
        self.assertEqual(statuses.count(OK), 1025)
        self.assertEqual(sum(phase.name == "erase" for phase in flash.trace), 1)
        program_phases = [phase for phase in flash.trace if phase.name == "program"]
        self.assertEqual(len(program_phases), 256 * 2)
        self.assertTrue(all(phase.length == 256 for phase in program_phases))
        self.assertEqual(flash.bytes[: len(payload)], payload)

    def test_timeout_after_ack_stops_at_first_block(self):
        device = KernelTransfer(NorFlash(), drop_completion=True)
        with self.assertRaisesRegex(RuntimeError, "completion status missing"):
            send_from_host(device, demo_app())
        # This is exactly the user's observed state: ACK 5 exists, but no
        # completion 0 means the host cannot safely send packet 2.
        self.assertEqual(device.address, APP_START + 55)

    def test_script_is_rejected_by_current_kernel_contract(self):
        device = KernelTransfer(NorFlash())
        packet = make_header(SCRIPT, 0, 3) + b"abc"
        self.assertEqual(device.receive(packet), [UNSUPPORTED])

    def test_invalid_app_address_is_rejected_before_flash(self):
        device = KernelTransfer(NorFlash())
        packet = make_header(APP, 0x9008_0000, 0x1_0000) + demo_app()[:55]
        self.assertEqual(device.receive(packet), [INVALID])
        self.assertEqual(device.flash.trace, [])

    def test_home_address_is_protected_from_usb_apps(self):
        device = KernelTransfer(NorFlash())
        packet = make_header(APP, HOME_START, 0x1_0000) + demo_app()[:55]
        self.assertEqual(device.receive(packet), [INVALID])
        self.assertEqual(device.flash.trace, [])

    def test_invalid_lcap_schema_is_rejected_before_flash(self):
        device = KernelTransfer(NorFlash())
        payload = bytearray(demo_app())
        payload[4:8] = (1).to_bytes(4, "little")
        packet = host_packets(APP, APP_START, bytes(payload))[0].data

        self.assertEqual(device.receive(packet), [INVALID])
        self.assertEqual(device.flash.trace, [])


class SourceContractTests(unittest.TestCase):
    def test_kernel_keeps_bootloader_program_sequence(self):
        source = (Path(__file__).parents[2] / "kernel/src/flash_update.rs").read_text()
        page = source[source.index("fn program_page"):source.index("struct Controller")]
        self.assertLess(page.index("write_command(0x33"), page.index("write_command(0x32"))

    def test_kernel_stages_page_before_unmapping_ospi(self):
        source = (Path(__file__).parents[2] / "kernel/src/flash_update.rs").read_text()
        program = source[source.index("pub fn program"):source.index("fn program_page")]
        self.assertLess(program.index("let mut page"), program.index("save_controller"))
        self.assertIn("read_volatile(source)", program)

    def test_kernel_bounds_flash_busy_wait(self):
        source = (Path(__file__).parents[2] / "kernel/src/flash_update.rs").read_text()
        ready = source[source.index("fn wait_flash_ready"):source.index("fn write_enable")]
        self.assertIn("DWT_STALL_LIMIT", ready)
        self.assertIn("now == last_cycle", ready)
        self.assertIn("Error::FlashBusy", ready)

    def test_home_filters_invalid_app_metadata_and_usb_reserves_slot(self):
        root = Path(__file__).parents[2]
        process = (root / "kernel/src/process.rs").read_text()
        usb = (root / "kernel/src/usb.rs").read_text()
        page = (root / "web/index.html").read_text()
        self.assertIn("app.ram_size as usize <= PAGE_SIZE", process)
        self.assertIn("app.icon_size == 0", process)
        self.assertIn("USER_APP_FLASH", process)
        self.assertIn("address == APP_START", usb)
        self.assertIn('value="0x90200000"', page)

    def test_app_deletion_is_hard_bound_to_user_slot(self):
        root = Path(__file__).parents[2]
        process = (root / "kernel/src/process.rs").read_text()
        syscalls = (root / "kernel/abi/src/syscalls.rs").read_text()
        settings = (root / "apps/settings/src/lib.rs").read_text()

        deletion = process[process.index("pub fn delete_user_app"):process.index("pub fn launch")]
        self.assertIn("app_at(USER_APP_FLASH)", deletion)
        self.assertIn("process.app.address() == USER_APP_FLASH", deletion)
        self.assertIn("erase_sector(USER_APP_FLASH)", deletion)
        self.assertNotIn("address:", deletion)
        self.assertIn("delete_user_app()", syscalls)
        self.assertIn("USER_APP_FLASH", settings)
        self.assertIn("librecalc_abi::delete_user_app()", settings)


if __name__ == "__main__":
    unittest.main()
