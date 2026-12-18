"""Exercise scientific input and history navigation in the headless N0120 emulator."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from PIL import Image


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

        cls.toolbox_frames = temporary / "toolbox-frames"
        toolbox_external = temporary / "toolbox-external.bin"
        toolbox_external.write_bytes(b"\xff")
        toolbox_replay = subprocess.run(
            [
                str(cls.emulator),
                "--exercise",
                "build/librecalc.dfu",
                str(toolbox_external),
                str(cls.toolbox_frames),
                "4",   # Leave the bootloader.
                "7",
                "16",  # Toolbox: categories.
                "7",
                "2", "7",  # Complex numbers.
                "2", "7",  # Arithmetic.
                "2", "7",  # Functions.
                "2", "7",  # CAS.
                "4",         # Open CAS; focus must start at its first item.
                "7",
                "2", "7", "2", "7", "2", "7",
                "2", "7", "2", "7", "2", "7",
                "2", "7", "2", "7", "2",  # Scroll beyond the viewport.
                "7",
                "5",         # Back: return to categories, do not close Toolbox.
            ],
            cwd=ROOT,
            env=environment,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=180,
        )
        if toolbox_replay.returncode:
            raise AssertionError(
                f"Calculation toolbox replay failed:\n{toolbox_replay.stdout}"
            )
        cls.toolbox_log = toolbox_replay.stdout

        def replay_calculation(name: str, keys: list[str]) -> tuple[Path, str]:
            frames = temporary / f"{name}-frames"
            external = temporary / f"{name}-external.bin"
            external.write_bytes(b"\xff")
            replay = subprocess.run(
                [
                    str(cls.emulator),
                    "--exercise",
                    "build/librecalc.dfu",
                    str(external),
                    str(frames),
                    *keys,
                ],
                cwd=ROOT,
                env=environment,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                timeout=180,
            )
            if replay.returncode:
                raise AssertionError(f"Calculation {name} replay failed:\n{replay.stdout}")
            return frames, replay.stdout

        shared_prefix = [
            "4",   # Leave the bootloader.
            "7",
            "30",  # 7
            "7",
            "40",  # ÷
            "7",
            "31",  # 8
            "52",  # EXE: 7/8
            "7",
        ]
        cls.ans_frames, ans_log = replay_calculation(
            "ans-regression",
            [
                *shared_prefix,
                "51",  # Ans
                "39",  # ×
                "43",  # 2
                "48",  # 0
                "52",  # EXE: Ans×20
                "7",
            ],
        )
        cls.manual_frames, manual_log = replay_calculation(
            "manual-reference",
            [
                *shared_prefix,
                "44",  # 3
                "37",  # 5
                "40",  # ÷
                "43",  # 2
                "52",  # EXE: 35/2
                "7",
            ],
        )
        cls.ans_log = ans_log + manual_log

    @classmethod
    def tearDownClass(cls) -> None:
        if hasattr(cls, "temporary"):
            cls.temporary.cleanup()

    def frame(self, number: int, key: int) -> bytes:
        return (self.frames / f"{number:02}-key-{key}.png").read_bytes()

    def toolbox_frame(self, number: int, key: int) -> bytes:
        return (self.toolbox_frames / f"{number:02}-key-{key}.png").read_bytes()

    def right_half(self, frames: Path, number: int, key: int) -> bytes:
        with Image.open(frames / f"{number:02}-key-{key}.png") as frame:
            return frame.crop((160, 0, 320, 240)).tobytes()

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

    def test_toolbox_submenu_scrolls_and_back_returns_to_categories(self) -> None:
        categories = self.toolbox_frame(3, 16)
        cas_first_item = self.toolbox_frame(13, 4)
        cas_scrolled = self.toolbox_frame(31, 2)
        categories_again = self.toolbox_frame(33, 5)
        self.assertNotEqual(cas_first_item, categories)
        self.assertNotEqual(cas_scrolled, cas_first_item)
        self.assertNotEqual(categories_again, cas_scrolled)
        self.assertGreater(len(cas_scrolled), 5_000)
        self.assertNotIn("unsupported instruction", self.toolbox_log)
        self.assertNotIn("fault", self.toolbox_log.lower())

    def test_ans_uses_one_state_for_exact_and_decimal_results(self) -> None:
        ans_result = self.right_half(self.ans_frames, 15, 7)
        manual_result = self.right_half(self.manual_frames, 15, 7)
        self.assertEqual(ans_result, manual_result)
        self.assertNotIn("unsupported instruction", self.ans_log)
        self.assertNotIn("fault", self.ans_log.lower())


if __name__ == "__main__":
    unittest.main()
