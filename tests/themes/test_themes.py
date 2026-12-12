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
    @staticmethod
    def minimal_manifest(root: Path, hooks: tuple[str, ...]) -> Path:
        manifest = json.loads(TOKYO_MANIFEST.read_text())
        manifest["id"] = "test-theme"
        manifest["name"] = "Test theme"
        manifest["icons"] = {}
        manifest["scripts"] = {}
        scripts = root / "scripts"
        scripts.mkdir()
        for hook in hooks:
            path = scripts / f"{hook}.rs"
            path.write_text(
                "use unbound_theme::Context;\n"
                "pub fn run(context: &mut Context) {\n"
                "    context.state[0] = context.state[0].wrapping_add(1);\n"
                "    context.pixel(1, 2, context.colors[5], 200);\n"
                "    context.request_frame(25);\n"
                "}\n",
                encoding="utf-8",
            )
            manifest["scripts"][hook] = f"scripts/{hook}.rs"
        source = root / "main.json"
        source.write_text(json.dumps(manifest), encoding="utf-8")
        return source

    def test_committed_tokyo_night_bundle_is_reproducible(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "tokyo.theme"
            build(TOKYO_MANIFEST, output)
            self.assertEqual(output.read_bytes(), TOKYO_BUNDLE.read_bytes())
        parsed = validate_bundle(TOKYO_BUNDLE.read_bytes())
        self.assertEqual(parsed["name"], "Tokyo Night")
        self.assertEqual(parsed["icons"], 7)
        self.assertEqual(parsed["version"], 2)
        self.assertEqual(parsed["scripts"], 3)
        self.assertLess(parsed["total"], SECTOR)

    def test_png_and_jpeg_icons_are_compiled_to_rgb565(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            Image.new("RGBA", (31, 19), (122, 162, 247, 128)).save(root / "one.png")
            Image.new("RGB", (17, 29), (187, 154, 247)).save(root / "two.jpg")
            manifest = json.loads(TOKYO_MANIFEST.read_text())
            manifest["icons"] = {"One": "one.png", "Two": "two.jpg"}
            manifest.pop("scripts")
            source = root / "main.json"
            source.write_text(json.dumps(manifest), encoding="utf-8")
            bundle = build(source)
            parsed = validate_bundle(bundle.read_bytes())
            self.assertEqual(parsed["icons"], 2)
            self.assertEqual(bundle.suffix, ".theme")

    def test_legacy_schema_one_effect_remains_compatible(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            manifest = json.loads(TOKYO_MANIFEST.read_text())
            manifest["schema"] = 1
            manifest["id"] = "legacy-theme"
            manifest["icons"] = {}
            manifest.pop("scripts")
            manifest["effect"] = {
                "type": "pixel_sparkle",
                "trigger": "focus_and_activate",
                "color": "#7aa2f7",
                "count": 6,
                "duration_ms": 420,
                "radius": 18,
            }
            source = root / "main.json"
            source.write_text(json.dumps(manifest), encoding="utf-8")
            parsed = validate_bundle(build(source).read_bytes())
            self.assertEqual(parsed["version"], 1)
            self.assertEqual(parsed["scripts"], 0)

    def test_each_native_hook_is_optional_and_compiled_into_the_bundle(self) -> None:
        for hooks in (("on_load",), ("on_frame",), ("on_click",), ("on_load", "on_frame", "on_click")):
            with self.subTest(hooks=hooks), tempfile.TemporaryDirectory() as folder:
                source = self.minimal_manifest(Path(folder), hooks)
                parsed = validate_bundle(build(source).read_bytes())
                self.assertEqual(parsed["scripts"], len(hooks))

    def test_invalid_manifest_and_rust_compile_errors_are_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "main.json"
            manifest = json.loads(TOKYO_MANIFEST.read_text())
            manifest["icons"] = {}
            manifest.pop("scripts")
            manifest["colors"]["background"] = "not-a-color"
            source.write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "invalid color"):
                build(source)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = self.minimal_manifest(root, ("on_frame",))
            (root / "scripts/on_frame.rs").write_text("this is not Rust", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "compilation failed"):
                build(source)

    def test_writable_native_sections_are_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = self.minimal_manifest(root, ("on_frame",))
            (root / "scripts/on_frame.rs").write_text(
                "use unbound_theme::Context;\n"
                "static mut BAD: u32 = 1;\n"
                "pub fn run(context: &mut Context) { unsafe {\n"
                "    core::ptr::write_volatile(core::ptr::addr_of_mut!(BAD), context.now_ms);\n"
                "} }\n",
                encoding="utf-8",
            )
            with self.assertRaisesRegex(ValueError, "writable ELF sections"):
                build(source)

    def test_non_inlined_rust_calls_use_supported_thumb_relocations(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = self.minimal_manifest(root, ("on_frame",))
            (root / "scripts/on_frame.rs").write_text(
                "use unbound_theme::Context;\n"
                "#[inline(never)]\n"
                "fn pulse(context: &mut Context) {\n"
                "    context.pixel(4, 5, context.colors[5], 220);\n"
                "}\n"
                "pub fn run(context: &mut Context) { pulse(context); }\n",
                encoding="utf-8",
            )
            bundle = build(source).read_bytes()
            validate_bundle(bundle)
            script_offset, script_length = struct.unpack_from("<II", bundle, 112)
            script = bundle[script_offset:script_offset + script_length]
            table = struct.unpack_from("<I", script, 32)[0]
            stride, count = struct.unpack_from("<HH", script, 46)
            sections = [
                struct.unpack_from("<10I", script, table + stride * index)
                for index in range(count)
            ]
            relocations = {
                struct.unpack_from("<I", script, section[4] + offset + 4)[0] & 0xFF
                for section in sections
                if section[1] == 9
                for offset in range(0, section[5], section[9])
            }
            self.assertTrue(relocations & {10, 30})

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

    def test_unknown_flags_and_invalid_script_descriptor_are_rejected_with_valid_checksum(self) -> None:
        for offset, value in ((22, 1), (126, 2), (127, 1)):
            with self.subTest(offset=offset):
                data = bytearray(self.bundle)
                data[offset] = value
                data[16:20] = bytes(4)
                struct.pack_into("<I", data, 16, fnv1a(data))
                with self.assertRaises(ValueError):
                    validate_bundle(bytes(data))

    def test_script_bytes_and_hook_offsets_are_covered_by_validation(self) -> None:
        script_offset = struct.unpack_from("<I", self.bundle, 112)[0]
        for offset in (script_offset, 120):
            with self.subTest(offset=offset):
                data = bytearray(self.bundle)
                if offset == 120:
                    struct.pack_into("<H", data, offset, 0xFFFE)
                else:
                    data[offset] ^= 0x5A
                data[16:20] = bytes(4)
                struct.pack_into("<I", data, 16, fnv1a(data))
                with self.assertRaises(ValueError):
                    validate_bundle(bytes(data))

    def test_out_of_bounds_elf_relocation_is_rejected(self) -> None:
        data = bytearray(self.bundle)
        script_offset = struct.unpack_from("<I", data, 112)[0]
        table = struct.unpack_from("<I", data, script_offset + 32)[0]
        stride, count = struct.unpack_from("<HH", data, script_offset + 46)
        sections = [
            struct.unpack_from("<10I", data, script_offset + table + stride * index)
            for index in range(count)
        ]
        relocation = next(section for section in sections if section[1] == 9)
        target = sections[relocation[7]]
        struct.pack_into("<I", data, script_offset + relocation[4], target[5])
        data[16:20] = bytes(4)
        struct.pack_into("<I", data, 16, fnv1a(data))
        with self.assertRaisesRegex(ValueError, "relocation outside target"):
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
        self.assertIn("version === 2", web)

    def test_kernel_usb_preflight_accepts_scripted_lcth_v2(self) -> None:
        kernel = (ROOT / "kernel/src/usb.rs").read_text()
        bundle = TOKYO_BUNDLE.read_bytes()
        first_block = host_packets(0x19, 0x9027_0000, bundle, TRANSFER_BLOCK)[0].data

        self.assertEqual(first_block[9:13], b"LCTH")
        self.assertEqual(struct.unpack_from("<H", first_block, 13)[0], 2)
        self.assertIn(
            "u16::from_le_bytes(data[4..6].try_into().unwrap()),\n"
            "                            1 | 2",
            kernel,
        )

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

    def test_native_script_abi_is_connected_from_kernel_to_ui(self) -> None:
        syscalls = (ROOT / "kernel/abi/src/syscalls.rs").read_text()
        kernel = (ROOT / "kernel/src/theme_script.rs").read_text()
        ui = (ROOT / "ui/src/ui.rs").read_text()
        sdk = (ROOT / "themes/sdk/src/lib.rs").read_text()
        self.assertIn("0x2D => fn theme_script", syscalls)
        self.assertIn("relocate_script", kernel)
        self.assertIn("SHF_WRITE", kernel)
        self.assertIn("(symbol & !1)", kernel)
        self.assertIn("call_theme_hook(ui.script.on_load", ui)
        self.assertIn("call_theme_hook(ui.script.on_frame", ui)
        self.assertIn("call_theme_hook(ui.script.on_click", ui)
        self.assertIn("pub use librecalc_abi", sdk)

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
