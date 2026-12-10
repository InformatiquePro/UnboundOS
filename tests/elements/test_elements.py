"""Boot and exercise the Elements app in the headless N0120 emulator."""

from __future__ import annotations

import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
DEFAULT_EMULATOR = ROOT.parent / "N0120-Emulator/target/dist/numworks-linux-x86_64"


class ElementsAppTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.emulator = Path(os.environ.get("EMULATOR", DEFAULT_EMULATOR))
        if not cls.emulator.is_file():
            raise unittest.SkipTest(
                "N0120 emulator missing; build ../N0120-Emulator or set EMULATOR"
            )

        build = subprocess.run(
            ["make", "all"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=180,
        )
        if build.returncode:
            raise AssertionError(f"Elements firmware build failed:\n{build.stdout[-8000:]}")

        cls.temporary = tempfile.TemporaryDirectory(prefix="librecalc-elements-")
        output = Path(cls.temporary.name) / "frames"
        external = Path(cls.temporary.name) / "external.bin"
        external.write_bytes(b"\xff")
        environment = os.environ.copy()
        environment.update(
            N120_EXERCISE_KEYBOARD="revised",
            N120_EXERCISE_BOOT_LCD_WRITES="1",
            N120_EXERCISE_BOOT_INSTRUCTIONS="2000000000",
            N120_EXERCISE_OBSERVE_SECONDS="1",
        )
        replay = subprocess.run(
            [
                str(cls.emulator),
                "--exercise",
                "build/librecalc.dfu",
                str(external),
                str(output),
                "4",  # Leave the bootloader and start Home.
                "7",
                "3",  # Calculation -> Clock.
                "7",
                "3",  # Clock -> Elements.
                "7",
                "4",  # Launch Elements while Home remains paused.
                "7",  # Let the table finish its first frame.
                "4",  # Open Hydrogen details.
                "7",
                "5",  # Return to the table.
                "7",
            ],
            cwd=ROOT,
            env=environment,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=120,
        )
        if replay.returncode:
            raise AssertionError(f"Elements emulator replay failed:\n{replay.stdout}")
        cls.output = output
        cls.log = replay.stdout

    @classmethod
    def tearDownClass(cls) -> None:
        if hasattr(cls, "temporary"):
            cls.temporary.cleanup()

    def test_table_opens_details_and_returns_without_crashing(self) -> None:
        table = (self.output / "08-key-7.png").read_bytes()
        details = (self.output / "10-key-7.png").read_bytes()
        returned = (self.output / "12-key-7.png").read_bytes()

        self.assertGreater(len(table), 20_000, "the periodic table was not rendered")
        self.assertNotEqual(details, table, "OK did not open the element details")
        self.assertEqual(returned, table, "Back did not restore the periodic table")
        self.assertNotIn("unsupported instruction", self.log)

        colors = [int(value) for value in re.findall(r"colors=(\d+)", self.log)]
        self.assertGreaterEqual(max(colors, default=0), 100)

    def test_element_records_remain_in_flash_instead_of_static_ram(self) -> None:
        sections = subprocess.run(
            ["arm-none-eabi-size", "-A", "build/elements.elf"],
            cwd=ROOT,
            check=True,
            text=True,
            stdout=subprocess.PIPE,
        ).stdout
        sizes = {
            fields[0]: int(fields[1])
            for line in sections.splitlines()
            if len(fields := line.split()) >= 2 and fields[1].isdigit()
        }
        self.assertGreater(sizes.get(".rodata", 0), 20_000)
        self.assertLessEqual(sizes.get(".data", 0) + sizes.get(".bss", 0), 4096)


if __name__ == "__main__":
    unittest.main()
