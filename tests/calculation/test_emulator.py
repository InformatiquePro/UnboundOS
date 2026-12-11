"""Exercise scientific input and history navigation in the headless N0120 emulator."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
DEFAULT_EMULATOR = ROOT.parent / "N0120-Emulator/target/dist/numworks-linux-x86_64"


class CalculationEmulatorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.emulator = Path(os.environ.get("EMULATOR", DEFAULT_EMULATOR))
        if not cls.emulator.is_file():
            raise unittest.SkipTest(
                "N0120 emulator missing; build ../N0120-Emulator or set EMULATOR"
            )
        build = subprocess.run(
            ["make", "all", "BOOT=calculation"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=240,
        )
        if build.returncode:
            raise AssertionError(f"Calculation firmware build failed:\n{build.stdout[-8000:]}")

        cls.temporary = tempfile.TemporaryDirectory(prefix="librecalc-calculation-")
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
                "4",   # Leave the bootloader; BOOT launches Calculation.
                "7",
                "43",  # 2
                "50",  # ×10^, with the caret in the exponent
                "46",  # −
                "44",  # 3
                "52",  # EXE: 2×10^-3
                "7",
                "1",   # Up: select the expression
                "7",
                "3",   # Right: select the result
                "7",
                "3",   # Right: select …
                "7",
                "4",   # OK: open alternative forms
                "7",
                "5",   # Back: close details
                "7",
                "0",   # Left: select the result again
                "4",   # OK: reuse it in the input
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
            raise AssertionError(f"Calculation emulator replay failed:\n{replay.stdout}")
        cls.log = replay.stdout

    @classmethod
    def tearDownClass(cls) -> None:
        if hasattr(cls, "temporary"):
            cls.temporary.cleanup()

    def frame(self, number: int, key: int) -> bytes:
        return (self.frames / f"{number:02}-key-{key}.png").read_bytes()

    def test_scientific_input_executes_without_fault(self) -> None:
        after_two = self.frame(3, 43)
        after_scientific_key = self.frame(4, 50)
        result = self.frame(7, 52)
        self.assertNotEqual(after_scientific_key, after_two)
        self.assertNotEqual(result, after_scientific_key)
        self.assertNotIn("unsupported instruction", self.log)
        self.assertNotIn("fault", self.log.lower())

    def test_each_history_target_has_visible_feedback(self) -> None:
        expression = self.frame(9, 1)
        result = self.frame(11, 3)
        more = self.frame(13, 3)
        self.assertNotEqual(expression, result)
        self.assertNotEqual(result, more)

    def test_more_opens_details_and_result_can_be_reused(self) -> None:
        more = self.frame(13, 3)
        details = self.frame(15, 4)
        reused = self.frame(20, 4)
        self.assertNotEqual(details, more)
        self.assertNotEqual(reused, details)
        self.assertGreater(len(details), 5_000)


if __name__ == "__main__":
    unittest.main()
