"""Compatibility tests for USB-installed native UnboundOS applications."""

from __future__ import annotations

import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
DEFAULT_EMULATOR = ROOT.parent / "N0120-Emulator/target/dist/numworks-linux-x86_64"
EXTERNAL_BASE = 0x9000_0000
USER_APP = 0x9020_0000


def external_image(dfuse: bytes, user_app: bytes) -> bytes:
    """Apply the external DFU elements and one installed app to erased NOR."""
    if not dfuse.startswith(b"DfuSe"):
        raise ValueError("firmware is not a DfuSe image")
    target = 11
    target_length = struct.unpack_from("<I", dfuse, target + 266)[0]
    cursor = target + 274
    end = cursor + target_length
    elements: list[tuple[int, bytes]] = []
    highest = USER_APP + len(user_app)
    while cursor < end:
        address, length = struct.unpack_from("<II", dfuse, cursor)
        cursor += 8
        data = dfuse[cursor : cursor + length]
        cursor += length
        if address >= EXTERNAL_BASE:
            elements.append((address, data))
            highest = max(highest, address + length)
    image = bytearray(b"\xff" * (highest - EXTERNAL_BASE))
    for address, data in elements:
        start = address - EXTERNAL_BASE
        image[start : start + len(data)] = data
    start = USER_APP - EXTERNAL_BASE
    image[start : start + len(user_app)] = user_app
    return bytes(image)


class ExternalNativeAppTests(unittest.TestCase):
    def test_graphite_shape_keeps_the_native_app_abi_prefix(self) -> None:
        source = (ROOT / "ui/src/lib.rs").read_text()
        start = source.index("pub enum Shape {")
        shape = source[start : source.index("\n}\n\nlibrary!", start)]
        variants = [
            shape.index("Fill"),
            shape.index("Outline"),
            shape.index("Text"),
            shape.index("Icon"),
            shape.index("Image"),
            shape.index("CellGrid"),
        ]
        self.assertEqual(variants, sorted(variants))

    def test_usb_slot_hello_world_launches_and_returns_to_home(self) -> None:
        emulator = Path(os.environ.get("EMULATOR", DEFAULT_EMULATOR))
        if not emulator.is_file():
            self.skipTest("N0120 emulator missing; build ../N0120-Emulator or set EMULATOR")

        build = subprocess.run(
            ["make", "all", "example-hello"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=180,
        )
        if build.returncode:
            self.fail(f"firmware or Hello World build failed:\n{build.stdout[-8000:]}")

        app = (ROOT / "build/examples/hello-world.bin").read_bytes()
        self.assertEqual(len(app), 0x1_0000)
        self.assertEqual(app[:8], b"LCAP\x02\x00\x00\x00")

        with tempfile.TemporaryDirectory(prefix="librecalc-native-app-") as temporary:
            temporary = Path(temporary)
            flash = temporary / "external.bin"
            frames = temporary / "frames"
            flash.write_bytes(external_image((ROOT / "build/librecalc.dfu").read_bytes(), app))
            environment = os.environ.copy()
            environment.update(
                N120_EXERCISE_KEYBOARD="revised",
                N120_EXERCISE_BOOT_LCD_WRITES="1",
                N120_EXERCISE_BOOT_INSTRUCTIONS="2000000000",
                N120_EXERCISE_OBSERVE_SECONDS="1",
            )
            replay = subprocess.run(
                [
                    str(emulator),
                    "--exercise",
                    "build/librecalc.dfu",
                    str(flash),
                    str(frames),
                    "4", "7",                    # Boot Home.
                    "2", "7", "2", "7", "2", "7",  # Last grid row.
                    "3", "7", "3", "7",        # Installed app.
                    "4", "7",                    # Launch and render.
                    "5", "7",                    # Back to Home.
                ],
                cwd=ROOT,
                env=environment,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                timeout=120,
            )
            if replay.returncode:
                self.fail(f"external app emulator replay failed:\n{replay.stdout}")

            selected = (frames / "12-key-7.png").read_bytes()
            running = (frames / "14-key-7.png").read_bytes()
            returned = (frames / "16-key-7.png").read_bytes()
            self.assertNotEqual(running, selected, "Hello World never replaced Home")
            self.assertEqual(returned, selected, "Back did not restore Home")
            self.assertGreater(len(running), 8_000, "Hello World did not render its text")
            self.assertNotIn("unsupported instruction", replay.stdout)
            colors = [int(value) for value in re.findall(r"colors=(\d+)", replay.stdout)]
            self.assertGreaterEqual(max(colors, default=0), 20)


if __name__ == "__main__":
    unittest.main()
