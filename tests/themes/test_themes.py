from __future__ import annotations

import json
import struct
import tempfile
import unittest
from pathlib import Path

from PIL import Image

from tests.themes.model import (
    DynamicStorage,
    SECTOR,
    SETTINGS,
    STATUS_DENIED,
    STATUS_OK,
    STATUS_THEME_INVALID,
    STATUS_THEME_PLACE,
    STATUS_THEME_STORAGE,
    ThemeProtocol,
    fnv1a,
    validate_bundle,
)
from tests.usb_transfer.model import MAX_PACKET, TRANSFER_BLOCK, host_packets, physical_packets
from tools.theme_builder import build

ROOT = Path(__file__).parents[2]
TOKYO_MANIFEST = ROOT / "themes/tokyo-night/main.json"
TOKYO_BUNDLE = ROOT / "themes/tokyo-night/tokyo-night.theme"


class ThemeBuilderTests(unittest.TestCase):
    def test_committed_tokyo_night_bundle_is_reproducible(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "tokyo.theme"
            build(TOKYO_MANIFEST, output)
            self.assertEqual(output.read_bytes(), TOKYO_BUNDLE.read_bytes())
        parsed = validate_bundle(TOKYO_BUNDLE.read_bytes())
        self.assertEqual(parsed["name"], "Tokyo Night")
        self.assertEqual(parsed["icons"], 7)
        self.assertLess(parsed["total"], SECTOR)

    def test_png_and_jpeg_icons_are_compiled_to_rgb565(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            Image.new("RGBA", (31, 19), (122, 162, 247, 128)).save(root / "one.png")
            Image.new("RGB", (17, 29), (187, 154, 247)).save(root / "two.jpg")
            manifest = json.loads(TOKYO_MANIFEST.read_text())
            manifest["icons"] = {"One": "one.png", "Two": "two.jpg"}
            source = root / "main.json"
            source.write_text(json.dumps(manifest), encoding="utf-8")
            bundle = build(source)
            parsed = validate_bundle(bundle.read_bytes())
            self.assertEqual(parsed["icons"], 2)
            self.assertEqual(bundle.suffix, ".theme")

    def test_invalid_manifest_limits_are_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "main.json"
            manifest = json.loads(TOKYO_MANIFEST.read_text())
            manifest["icons"] = {}
            manifest["effect"]["count"] = 13
            source.write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "count"):
                build(source)

    def test_theme_id_cannot_escape_the_theme_folder(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "main.json"
            manifest = json.loads(TOKYO_MANIFEST.read_text())
            manifest["icons"] = {}
            manifest["id"] = "../../outside"
            source.write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "id"):
                build(source)


class ThemeFormatTests(unittest.TestCase):
    def setUp(self) -> None:
        self.bundle = TOKYO_BUNDLE.read_bytes()

    def corrupt(self, offset: int, value: int) -> bytes:
        data = bytearray(self.bundle)
        data[offset] = value
        return bytes(data)

    def test_magic_version_size_and_checksum_corruption_are_rejected(self) -> None:
        for offset in (0, 4, 8, 16, 40, len(self.bundle) - 1):
            with self.subTest(offset=offset), self.assertRaises(ValueError):
                validate_bundle(self.corrupt(offset, self.bundle[offset] ^ 0x5A))

    def test_icon_offset_outside_bundle_is_rejected_with_valid_checksum(self) -> None:
        data = bytearray(self.bundle)
        struct.pack_into("<I", data, 132, len(data) + 1)
        data[16:20] = bytes(4)
        struct.pack_into("<I", data, 16, fnv1a(data))
        with self.assertRaisesRegex(ValueError, "outside"):
            validate_bundle(bytes(data))

    def test_unknown_flags_and_unsafe_effect_are_rejected_with_valid_checksum(self) -> None:
        for offset, value in ((22, 1), (112, 2), (114, 13), (115, 49)):
            with self.subTest(offset=offset):
                data = bytearray(self.bundle)
                data[offset] = value
                data[16:20] = bytes(4)
                struct.pack_into("<I", data, 16, fnv1a(data))
                with self.assertRaises(ValueError):
                    validate_bundle(bytes(data))


class DynamicStorageTests(unittest.TestCase):
    def test_themes_and_nwa_share_first_fit_storage_without_fixed_reservation(self) -> None:
        storage = DynamicStorage()
        first = storage.reserve(0x18000)
        self.assertIsNotNone(first)
        storage.install(first, 0x18000, "nwa")
        theme = storage.reserve(len(TOKYO_BUNDLE.read_bytes()))
        self.assertEqual(theme, first + 2 * SECTOR)
        storage.install(theme, len(TOKYO_BUNDLE.read_bytes()), "theme")
        storage.delete(first, "nwa")
        self.assertEqual(storage.reserve(0x8000), first)

    def test_allocator_skips_settings_sector_and_uses_space_after_it(self) -> None:
        storage = DynamicStorage()
        before_settings = SETTINGS - 0x90210000
        address = storage.reserve(before_settings)
        storage.install(address, before_settings, "nwa")
        self.assertEqual(storage.reserve(SECTOR), SETTINGS + SECTOR)

    def test_init_locks_exact_address_and_length(self) -> None:
        protocol = ThemeProtocol(DynamicStorage())
        bundle = TOKYO_BUNDLE.read_bytes()
        address = protocol.init_theme(len(bundle))
        self.assertIsNotNone(address)
        self.assertFalse(protocol.send_theme(address + SECTOR, bundle))
        self.assertFalse(protocol.send_theme(address, bundle + b"x"))
        self.assertTrue(protocol.send_theme(address, bundle))

    def test_second_init_and_corrupt_bundle_are_rejected(self) -> None:
        protocol = ThemeProtocol(DynamicStorage())
        bundle = bytearray(TOKYO_BUNDLE.read_bytes())
        address = protocol.init_theme(len(bundle))
        self.assertIsNone(protocol.init_theme(len(bundle)))
        bundle[-1] ^= 1
        self.assertFalse(protocol.send_theme(address, bytes(bundle)))

    def test_interrupted_transfer_releases_space_and_authorization(self) -> None:
        storage = DynamicStorage()
        protocol = ThemeProtocol(storage)
        bundle = TOKYO_BUNDLE.read_bytes()
        address = protocol.init_theme(len(bundle))
        protocol.disconnect()
        self.assertFalse(protocol.send_theme(address, bundle))
        self.assertEqual(protocol.init_theme(len(bundle)), address)

    def test_protocol_returns_real_statuses_and_blocks_nwa_during_theme_reservation(self) -> None:
        protocol = ThemeProtocol(DynamicStorage())
        bundle = TOKYO_BUNDLE.read_bytes()
        status, address = protocol.init_theme_reply(len(bundle))
        self.assertEqual(status, STATUS_THEME_PLACE)
        self.assertIsNotNone(address)
        self.assertIsNone(protocol.init_nwa(SECTOR))
        self.assertEqual(protocol.init_theme_reply(len(bundle)), (STATUS_THEME_STORAGE, None))
        self.assertEqual(protocol.send_theme_reply(address + SECTOR, bundle), STATUS_DENIED)
        corrupt = bytearray(bundle)
        corrupt[-1] ^= 1
        self.assertEqual(protocol.send_theme_reply(address, bytes(corrupt)), STATUS_THEME_INVALID)
        status, address = protocol.init_theme_reply(len(bundle))
        self.assertEqual(status, STATUS_THEME_PLACE)
        self.assertEqual(protocol.send_theme_reply(address, bundle), STATUS_OK)

    def test_theme_legacy_and_fast_usb_framing_stays_full_speed_safe(self) -> None:
        bundle = TOKYO_BUNDLE.read_bytes()
        for command, block_size in ((0x18, MAX_PACKET), (0x19, TRANSFER_BLOCK)):
            with self.subTest(command=command):
                blocks = host_packets(command, 0x9021_0000, bundle, block_size)
                self.assertEqual(blocks[0].data[0], command)
                self.assertTrue(all(len(block.data) <= block_size for block in blocks))
                self.assertTrue(
                    all(
                        len(packet) <= MAX_PACKET
                        for block in blocks
                        for packet in physical_packets(block.data)
                    )
                )
                rebuilt = b"".join(
                    block.data[9:] if index == 0 else block.data
                    for index, block in enumerate(blocks)
                )
                self.assertEqual(rebuilt, bundle)


class SourceContractTests(unittest.TestCase):
    def test_kernel_and_browser_use_two_phase_theme_protocol(self) -> None:
        kernel = (ROOT / "kernel/src/usb.rs").read_text()
        web = (ROOT / "web/usb.js").read_text()
        self.assertIn("INIT_THEME: u8 = 0x17", kernel)
        self.assertIn("SEND_THEME: u8 = 0x18", kernel)
        self.assertIn("SEND_THEME_FAST: u8 = 0x19", kernel)
        self.assertIn("THEME_RESERVATION", kernel)
        self.assertIn("requestThemePlacement", web)
        self.assertIn("USB.initTheme", web)
        self.assertIn("USB.theme", web)

    def test_shared_allocator_recognizes_nwa_and_theme_records(self) -> None:
        source = (ROOT / "kernel/src/storage.rs").read_text()
        nwa = (ROOT / "kernel/src/nwa_driver/storage.rs").read_text()
        self.assertIn('u32::from_le_bytes(*b"UNWA")', source)
        self.assertIn('u32::from_le_bytes(*b"LCTH")', source)
        self.assertIn("valid_theme_checksum", source)
        self.assertIn("pub fn record_start", source)
        self.assertIn("crate::storage::reserve", nwa)

    def test_feature_does_not_reference_bootloader_or_hardware_writes(self) -> None:
        theme = (ROOT / "kernel/src/theme.rs").read_text()
        usb = (ROOT / "kernel/src/usb.rs").read_text()
        self.assertNotIn("bootloader", theme.lower())
        self.assertNotIn("0x080", theme + usb)

    def test_last_storage_sector_erase_and_internal_setting_are_guarded(self) -> None:
        storage = (ROOT / "kernel/src/storage.rs").read_text()
        syscalls = (ROOT / "kernel/abi/src/syscalls.rs").read_text()
        self.assertIn("address.checked_add(SECTOR_SIZE) == Some(end)", storage)
        self.assertIn("key == librecalc_abi::setting::ACTIVE_THEME", syscalls)

    def test_theme_size_is_bounded_to_one_sector_in_kernel_and_browser(self) -> None:
        theme = (ROOT / "kernel/src/theme.rs").read_text()
        web = (ROOT / "web/usb.js").read_text()
        self.assertIn("const MAX_SIZE: u32 = storage::SECTOR_SIZE", theme)
        self.assertIn("data.byteLength > 0x10000", web)


if __name__ == "__main__":
    unittest.main()
