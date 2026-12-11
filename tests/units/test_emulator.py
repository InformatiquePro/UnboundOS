"""Boot and navigate the Units app in the headless N0120 emulator."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
DEFAULT_EMULATOR = ROOT.parent / "N0120-Emulator/target/dist/numworks-linux-x86_64"


class UnitsEmulatorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.emulator = Path(os.environ.get("EMULATOR", DEFAULT_EMULATOR))
        if not cls.emulator.is_file():
            raise unittest.SkipTest(
                "N0120 emulator missing; build ../N0120-Emulator or set EMULATOR"
            )

        build = subprocess.run(
            ["make", "all", "BOOT=units"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=240,
        )
        if build.returncode:
            raise AssertionError(f"Units firmware build failed:\n{build.stdout[-8000:]}")

        cls.temporary = tempfile.TemporaryDirectory(prefix="librecalc-units-")
        temporary = Path(cls.temporary.name)
        cls.frames = temporary / "frames"
        external = temporary / "external.bin"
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
                str(cls.frames),
                "4",   # Leave the bootloader; BOOT launches Units.
                "7",
                "16",  # Toolbox: open formulas.
                "7",
                "3",   # Move to the conversion tab.
                "7",
                "4",   # Open that tab.
                "7",
                "5",   # Close the toolbox.
                "7",
            ],
            cwd=ROOT,
            env=environment,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=180,
        )
        if replay.returncode:
            raise AssertionError(f"Units emulator replay failed:\n{replay.stdout}")
        cls.log = replay.stdout

    @classmethod
    def tearDownClass(cls) -> None:
        if hasattr(cls, "temporary"):
            cls.temporary.cleanup()

    def frame(self, number: int, key: int) -> bytes:
        return (self.frames / f"{number:02}-key-{key}.png").read_bytes()

    def test_app_and_toolbox_render_without_fault(self) -> None:
        application = self.frame(2, 7)
        toolbox = self.frame(4, 7)
        conversion_tab = self.frame(8, 7)
        closed = self.frame(10, 7)
        self.assertGreater(len(application), 5_000)
        self.assertNotEqual(toolbox, application)
        self.assertNotEqual(conversion_tab, toolbox)
        self.assertNotEqual(closed, conversion_tab)
        self.assertNotIn("unsupported instruction", self.log)
        self.assertNotIn("fault", self.log.lower())


if __name__ == "__main__":
    unittest.main()
