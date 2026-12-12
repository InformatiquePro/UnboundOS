"""Navigate the Grapher in the headless N0120 emulator."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
DEFAULT_EMULATOR = ROOT.parent / "N0120-Emulator/target/dist/numworks-linux-x86_64"


class GrapherEmulatorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.emulator = Path(os.environ.get("EMULATOR", DEFAULT_EMULATOR))
        if not cls.emulator.is_file():
            raise unittest.SkipTest(
                "N0120 emulator missing; build ../N0120-Emulator or set EMULATOR"
            )
        build = subprocess.run(
            ["make", "all", "BOOT=grapher"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=240,
        )
        if build.returncode:
            raise AssertionError(f"Grapher firmware build failed:\n{build.stdout[-8000:]}")

        cls.temporary = tempfile.TemporaryDirectory(prefix="librecalc-grapher-")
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
                "4", "7",       # Launch Grapher.
                "4", "7",       # Open templates.
                "4", "7",       # Choose f(x)=x; editor opens.
                "4", "7",       # Validate the expression.
                "3", "7",       # Graph tab.
                "2", "7",       # Enter free trace.
                "4", "7",       # Follow the nearest curve.
                "3", "7",       # Move along the curve.
                "5", "7",       # Leave trace.
                "3", "7",       # Table tab.
                "4", "7",       # Open table settings.
                "2", "7",       # Select the end value.
                "2", "7",       # Select the step.
                "5", "7",       # Apply and close.
            ],
            cwd=ROOT,
            env=environment,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=180,
        )
        if replay.returncode:
            raise AssertionError(f"Grapher emulator replay failed:\n{replay.stdout}")
        cls.log = replay.stdout

    @classmethod
    def tearDownClass(cls) -> None:
        if hasattr(cls, "temporary"):
            cls.temporary.cleanup()

    def frame(self, number: int, key: int) -> bytes:
        return (self.frames / f"{number:02}-key-{key}.png").read_bytes()

    def test_templates_graph_trace_and_table_render_without_fault(self) -> None:
        templates = self.frame(4, 7)
        graph = self.frame(10, 7)
        free_trace = self.frame(12, 7)
        followed = self.frame(14, 7)
        table = self.frame(20, 7)
        settings = self.frame(22, 7)
        self.assertGreater(len(graph), 5_000)
        self.assertNotEqual(templates, graph)
        self.assertNotEqual(graph, free_trace)
        self.assertNotEqual(free_trace, followed)
        self.assertNotEqual(table, graph)
        self.assertNotEqual(settings, table)
        self.assertNotIn("unsupported instruction", self.log)
        self.assertNotIn("fault", self.log.lower())


if __name__ == "__main__":
    unittest.main()
