"""Boot and navigate Suite in the headless N0120 emulator."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
DEFAULT_EMULATOR = ROOT.parent / "N0120-Emulator/target/dist/numworks-linux-x86_64"


class SuiteEmulatorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.emulator = Path(os.environ.get("EMULATOR", DEFAULT_EMULATOR))
        if not cls.emulator.is_file():
            raise unittest.SkipTest(
                "N0120 emulator missing; build ../N0120-Emulator or set EMULATOR"
            )
        build = subprocess.run(
            ["make", "all", "BOOT=suite"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=240,
        )
        if build.returncode:
            raise AssertionError(f"Suite firmware build failed:\n{build.stdout[-8000:]}")

        cls.temporary = tempfile.TemporaryDirectory(prefix="librecalc-suite-")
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
                str(cls.emulator), "--exercise", "build/librecalc.dfu",
                str(external), str(cls.frames),
                "4", "7",       # Launch Suite.
                "4", "7",       # Open the add dialog.
                "2", "7",       # Select first-order recurrence.
                "4", "7",       # Add U and open its editor.
                "4", "7",       # Validate U.
                "2", "7",       # Select the add row.
                "4", "7",       # Open the add dialog.
                "2", "7", "2", "7",  # Select second-order recurrence.
                "4", "7",       # Add V with a V-based default.
                "4", "7",       # Validate V.
                "52", "7",      # Open V options.
                "5", "7",       # Close options.
                "3", "7",       # Graph tab.
                "2", "7",       # Enter trace.
                "3", "7",       # Move trace right.
                "5", "7",       # Leave trace.
                "3", "7",       # Table tab.
                "4", "7",       # Open table settings.
                "5", "7",       # Cancel settings.
            ],
            cwd=ROOT,
            env=environment,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=180,
        )
        if replay.returncode:
            raise AssertionError(f"Suite emulator replay failed:\n{replay.stdout}")
        cls.log = replay.stdout

    @classmethod
    def tearDownClass(cls) -> None:
        if hasattr(cls, "temporary"):
            cls.temporary.cleanup()

    def frame(self, number: int, key: int) -> bytes:
        return (self.frames / f"{number:02}-key-{key}.png").read_bytes()

    def test_sequences_options_graph_trace_and_table_render_without_fault(self) -> None:
        expressions = self.frame(22, 7)
        options = self.frame(24, 7)
        graph = self.frame(28, 7)
        trace = self.frame(32, 7)
        table = self.frame(36, 7)
        settings = self.frame(38, 7)
        self.assertGreater(len(expressions), 5_000)
        self.assertNotEqual(options, expressions)
        self.assertNotEqual(graph, expressions)
        self.assertNotEqual(trace, graph)
        self.assertNotEqual(table, graph)
        self.assertNotEqual(settings, table)
        self.assertNotIn("unsupported instruction", self.log)
        self.assertNotIn("fault", self.log.lower())


if __name__ == "__main__":
    unittest.main()
