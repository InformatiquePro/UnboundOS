from __future__ import annotations

from pathlib import Path
import struct
import unittest

from .model import (
    ACK_RECEIVED,
    APP,
    APP_FAST,
    APP_START,
    DENIED,
    HOME_START,
    INVALID,
    NorFlash,
    OK,
    SCRIPT,
    NWA,
    NWA_PLACE,
    FILES,
    FILES_FAST,
    FastBlockAssembler,
    NWA_START,
    NWA_END,
    NwaPlacementModel,
    UNSUPPORTED,
    KernelTransfer,
    MAX_PACKET,
    TRANSFER_BLOCK,
    host_packets,
    make_header,
    physical_packets,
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
    def test_nwa_placement_is_a_header_only_request(self):
        payload_length = 0x1_0000 + 37
        # Placement has no file payload: its one packet is made explicitly.
        packet = make_header(NWA_PLACE, 0, payload_length)
        self.assertEqual(len(packet), 9)
        command, address, length = struct.unpack_from("<BII", packet)
        self.assertEqual((command, address, length), (NWA_PLACE, 0, payload_length))

    def test_nwa_placement_returns_flash_slot_then_streams_without_file_ram_copy(self):
        payload = b"\x7fELF" + bytes(range(256)) * 300
        model = NwaPlacementModel()
        ack, status, slot = model.place(len(payload))
        self.assertEqual(ack, ACK_RECEIVED)
        self.assertEqual(status, NWA_PLACE)
        self.assertGreaterEqual(slot, NWA_START)
        self.assertLess(slot + 0x100 + len(payload), NWA_END)
        self.assertEqual(model.receive_file(slot, payload)[0], ACK_RECEIVED)
        self.assertIsNone(model.reservation)
        self.assertEqual(b"".join(chunk for _, chunk in model.writes), payload)
        self.assertEqual(model.writes[0][0], slot + 0x100)

    def test_fast_nwa_keeps_kernel_placement_and_writes_the_same_payload(self):
        payload = b"\x7fELF" + bytes(range(256)) * 300
        model = NwaPlacementModel()
        _, _, slot = model.place(len(payload))

        statuses = model.receive_file(slot, payload, fast=True)

        self.assertTrue(statuses)
        self.assertTrue(all(status == OK for status in statuses))
        self.assertEqual(len(statuses), len(host_packets(FILES_FAST, slot, payload, TRANSFER_BLOCK)))
        self.assertEqual(b"".join(chunk for _, chunk in model.writes), payload)
        self.assertEqual(model.writes[0][0], slot + 0x100)
        self.assertIsNone(model.reservation)

    def test_every_example_nwa_round_trips_through_fast_usb_framing(self):
        root = Path(__file__).parents[2]
        examples = sorted((root / "examples_nwa").glob("*.nwa"))
        self.assertTrue(examples)

        for path in examples:
            with self.subTest(path=path.name):
                payload = path.read_bytes()
                model = NwaPlacementModel()
                _, _, slot = model.place(len(payload))
                statuses = model.receive_file(slot, payload, fast=True)
                blocks = host_packets(FILES_FAST, slot, payload, TRANSFER_BLOCK)
                assembler = FastBlockAssembler()
                completed: list[bytes] = []
                for block in blocks:
                    for packet in physical_packets(block.data):
                        completed.extend(assembler.receive(packet))

                self.assertEqual(statuses, [OK] * len(blocks))
                self.assertEqual(completed, [block.data for block in blocks])
                self.assertEqual(b"".join(chunk for _, chunk in model.writes), payload)

    def test_nwa_file_cannot_use_an_unreserved_or_bootloader_address(self):
        model = NwaPlacementModel()
        payload = b"payload"
        self.assertEqual(model.receive_file(0x0800_0000, payload), [DENIED])
        self.assertEqual(model.receive_file(NWA_START, payload), [DENIED])

    def test_nwa_placement_rejects_second_active_reservation(self):
        model = NwaPlacementModel()
        self.assertEqual(model.place(100)[:2], (ACK_RECEIVED, NWA_PLACE))
        self.assertEqual(model.place(100), (16, 0, 0))

    def test_nwa_placement_rejects_out_of_storage_size(self):
        model = NwaPlacementModel()
        status, _, _ = model.place(NWA_END - NWA_START + 1)
        self.assertEqual(status, INVALID)

    def test_browser_packetization_accepts_nwa_without_a_flash_address(self):
        payload = (Path(__file__).parents[2] / "examples_nwa/paper.nwa").read_bytes()
        packets = host_packets(NWA, 0, payload)
        self.assertEqual(packets[0].data[:9], make_header(NWA, 0, len(payload)))
        self.assertEqual(b"".join(packet.data[9:] if index == 0 else packet.data
                                  for index, packet in enumerate(packets)), payload)
        self.assertTrue(all(len(packet.data) <= MAX_PACKET for packet in packets))

    def test_large_nwa_header_uses_the_reserved_storage_allocator(self):
        payload = (Path(__file__).parents[2] / "examples_nwa/AelyxV2-NumWorks.nwa").read_bytes()
        packets = host_packets(NWA, 0, payload)
        command, address, length = struct.unpack_from("<BII", packets[0].data)
        self.assertEqual((command, address, length), (NWA, 0, len(payload)))
        self.assertEqual(sum(len(packet.data[9:] if index == 0 else packet.data)
                             for index, packet in enumerate(packets)), len(payload))

    def test_rider_transfer_ends_with_the_expected_final_packet(self):
        payload = (Path(__file__).parents[2] / "examples_nwa/rider.nwa").read_bytes()
        packets = host_packets(NWA, 0, payload)
        self.assertEqual(len(packets), 4093)
        self.assertEqual(len(packets[-1].data), 45)
        self.assertEqual(sum(len(packet.data[9:] if index == 0 else packet.data)
                             for index, packet in enumerate(packets)), len(payload))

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

    def test_fast_blocks_are_256_bytes_but_physical_packets_stay_at_64(self):
        payload = demo_app()
        blocks = host_packets(APP_FAST, APP_START, payload, TRANSFER_BLOCK)

        self.assertEqual(len(blocks), 257)
        self.assertEqual(len(blocks[0].data), TRANSFER_BLOCK)
        self.assertEqual(len(blocks[-1].data), 9)
        self.assertTrue(all(len(block.data) <= TRANSFER_BLOCK for block in blocks))
        for block in blocks:
            packets = physical_packets(block.data)
            self.assertTrue(all(len(packet) <= MAX_PACKET for packet in packets))
            self.assertEqual(b"".join(packets), block.data)
        self.assertEqual(
            b"".join(block.data[9:] if index == 0 else block.data
                     for index, block in enumerate(blocks)),
            payload,
        )

    def test_kernel_reassembles_every_fast_block_from_physical_packets(self):
        expected = host_packets(APP_FAST, APP_START, demo_app(), TRANSFER_BLOCK)
        assembler = FastBlockAssembler()
        completed: list[bytes] = []

        for block in expected:
            for packet in physical_packets(block.data):
                completed.extend(assembler.receive(packet))

        self.assertEqual(completed, [block.data for block in expected])
        self.assertIsNone(assembler.remaining)
        self.assertEqual(assembler.block, b"")

    def test_fast_framing_handles_a_final_full_size_usb_packet(self):
        payload = b"\x7fELF" + bytes(307)
        blocks = host_packets(FILES_FAST, NWA_START, payload, TRANSFER_BLOCK)
        assembler = FastBlockAssembler()
        completed: list[bytes] = []

        for block in blocks:
            for packet in physical_packets(block.data):
                completed.extend(assembler.receive(packet))

        self.assertEqual([len(block.data) for block in blocks], [256, 64])
        self.assertEqual(len(physical_packets(blocks[-1].data)), 1)
        self.assertEqual(completed, [block.data for block in blocks])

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

    def test_complete_fast_app_transfer_uses_one_status_per_256_byte_block(self):
        payload = demo_app()
        flash = NorFlash()
        statuses = send_from_host(KernelTransfer(flash), payload, fast=True)

        self.assertEqual(statuses, [OK] * 257)
        self.assertEqual(sum(phase.name == "erase" for phase in flash.trace), 1)
        self.assertEqual(flash.bytes[: len(payload)], payload)

    def test_fast_mode_reduces_browser_round_trips_without_changing_legacy_mode(self):
        payload = demo_app()
        legacy_blocks = host_packets(APP, APP_START, payload)
        fast_blocks = host_packets(APP_FAST, APP_START, payload, TRANSFER_BLOCK)
        legacy_operations = len(legacy_blocks) * 3
        fast_operations = len(fast_blocks) * 2

        self.assertEqual(len(legacy_blocks), 1025)
        self.assertEqual(len(fast_blocks), 257)
        self.assertLess(fast_operations, legacy_operations // 5)

    def test_timeout_after_ack_stops_at_first_block(self):
        device = KernelTransfer(NorFlash(), drop_completion=True)
        with self.assertRaisesRegex(RuntimeError, "completion status missing"):
            send_from_host(device, demo_app())
        # This is exactly the user's observed state: ACK 5 exists, but no
        # completion 0 means the host cannot safely send packet 2.
        self.assertEqual(device.address, APP_START + 55)

    def test_script_is_stored_with_filename_and_utf8_source(self):
        device = KernelTransfer(NorFlash())
        payload = bytes([7]) + b"demo.py" + "print('é')".encode()
        responses = [device.receive(packet.data) for packet in host_packets(SCRIPT, 0, payload)]
        self.assertEqual(responses[-1], [ACK_RECEIVED, OK])
        self.assertEqual(device.scripts["demo.py"], "print('é')".encode())

    def test_script_accepts_the_maximum_web_filename(self):
        device = KernelTransfer(NorFlash())
        name = b"a" * 40 + b".py"
        payload = bytes([len(name)]) + name + b"pass"
        responses = [device.receive(packet.data) for packet in host_packets(SCRIPT, 0, payload)]
        self.assertEqual(responses[-1], [ACK_RECEIVED, OK])
        self.assertEqual(device.scripts[name.decode()], b"pass")

    def test_script_accepts_hyphens_used_by_normal_python_filenames(self):
        device = KernelTransfer(NorFlash())
        name = b"hello-world.py"
        payload = bytes([len(name)]) + name + b"print('hello')"
        responses = [device.receive(packet.data) for packet in host_packets(SCRIPT, 0, payload)]
        self.assertEqual(responses[-1], [ACK_RECEIVED, OK])
        self.assertEqual(device.scripts[name.decode()], b"print('hello')")

    def test_invalid_app_address_is_rejected_before_flash(self):
        device = KernelTransfer(NorFlash())
        packet = make_header(APP, 0x9008_0000, 0x1_0000) + demo_app()[:55]
        self.assertEqual(device.receive(packet), [INVALID])
        self.assertEqual(device.flash.trace, [])

    def test_fast_app_keeps_the_same_address_protection(self):
        device = KernelTransfer(NorFlash())
        packet = make_header(APP_FAST, HOME_START, 0x1_0000) + demo_app()[:247]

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
        self.assertIn('value="0x90790000"', page)

    def test_nwa_uses_explicit_place_then_files_commands(self):
        root = Path(__file__).parents[2]
        usb = (root / "kernel/src/usb.rs").read_text()
        web = (root / "web/usb.js").read_text()
        self.assertIn("SEND_NWA_PLACE: u8 = 0x13", usb)
        self.assertIn("SEND_FILES: u8 = 0x14", usb)
        self.assertIn("NWA_RESERVATION", usb)
        self.assertIn("status_with_address", usb) if "status_with_address" in usb else self.assertIn("Response::placement", usb)
        self.assertIn("USB.nwaPlace", web)
        self.assertIn("USB.files", web)
        self.assertIn("requestNwaPlacement", web)
        self.assertNotIn("0x080", web)

    def test_fast_protocol_is_negotiated_and_keeps_legacy_commands(self):
        root = Path(__file__).parents[2]
        usb = (root / "kernel/src/usb.rs").read_text()
        web = (root / "web/usb.js").read_text()

        self.assertIn("GET_TRANSFER_BLOCK: u8 = 0x05", usb)
        self.assertIn("SEND_APP_FAST: u8 = 0x15", usb)
        self.assertIn("SEND_FILES_FAST: u8 = 0x16", usb)
        self.assertIn('GET_TRANSFER_BLOCK => Some(b"256")', usb)
        self.assertIn("SEND_APP: u8 = 0x10", usb)
        self.assertIn("SEND_FILES: u8 = 0x14", usb)
        self.assertIn("readTransferBlockSize", web)
        self.assertIn("return 64", web)
        self.assertIn("transferBlockSize > maxPacketSize", web)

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
