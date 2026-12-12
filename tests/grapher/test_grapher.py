"""Run the real Grapher core and enforce its modular architecture."""

from __future__ import annotations

from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
SOURCE = ROOT / "apps/grapher/src"
HARNESS = Path(__file__).with_name("engine_harness.rs")


class GrapherCoreTests(unittest.TestCase):
    def test_real_rust_core_handles_user_input_matrix(self) -> None:
        with tempfile.TemporaryDirectory(prefix="librecalc-grapher-tests-") as temporary:
            binary = Path(temporary) / "grapher-core-tests"
            compile_result = subprocess.run(
                ["rustc", "--edition=2024", "--test", str(HARNESS), "-o", str(binary)],
                cwd=ROOT,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                timeout=60,
            )
            self.assertEqual(compile_result.returncode, 0, compile_result.stdout)
            tests = subprocess.run(
                [str(binary), "--nocapture"],
                cwd=ROOT,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                timeout=60,
            )
            self.assertEqual(tests.returncode, 0, tests.stdout)


class GrapherArchitectureTests(unittest.TestCase):
    def test_application_is_split_by_responsibility(self) -> None:
        expected = {
            "app.rs", "classification.rs", "compiler.rs", "constants.rs",
            "drawing.rs", "editor.rs", "formula.rs", "function_options.rs",
            "graph_grid.rs", "graph_math.rs", "graph_view.rs", "input.rs", "model.rs",
            "modals.rs", "numbers.rs", "table_settings.rs", "table_view.rs",
            "template_picker.rs", "trace.rs", "view.rs", "window.rs",
        }
        files = {path.name for path in SOURCE.glob("*.rs")}
        self.assertTrue(expected.issubset(files), expected - files)
        self.assertLess(len((SOURCE / "lib.rs").read_text().splitlines()), 50)

    def test_pure_core_does_not_depend_on_the_user_interface(self) -> None:
        for module in ["formula.rs", "graph_math.rs", "numbers.rs"]:
            source = (SOURCE / module).read_text()
            with self.subTest(module=module):
                self.assertNotIn("graphite_ui", source)
                self.assertNotIn("librecalc_abi", source)

    def test_modules_remain_small_enough_to_review(self) -> None:
        oversized = {
            path.name: len(path.read_text().splitlines())
            for path in SOURCE.glob("*.rs")
            if len(path.read_text().splitlines()) > 300
        }
        self.assertEqual(oversized, {})


if __name__ == "__main__":
    unittest.main()
