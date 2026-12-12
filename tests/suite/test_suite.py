"""Execute the real Suite core and enforce its modular architecture."""

from __future__ import annotations

from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
SOURCE = ROOT / "apps/suite/src"
HARNESS = Path(__file__).with_name("engine_harness.rs")


class SuiteCoreTests(unittest.TestCase):
    def test_real_rust_core_handles_user_input_matrix(self) -> None:
        with tempfile.TemporaryDirectory(prefix="librecalc-suite-tests-") as temporary:
            binary = Path(temporary) / "suite-core-tests"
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


class SuiteArchitectureTests(unittest.TestCase):
    def test_application_is_split_by_responsibility(self) -> None:
        expected = {
            "add_modal.rs", "app.rs", "compiler.rs", "constants.rs",
            "delete_modal.rs", "drawing.rs", "editor.rs", "evaluation.rs",
            "expressions_view.rs", "graph_grid.rs", "graph_math.rs", "graph_view.rs",
            "initials_modal.rs", "input.rs", "model.rs", "modals.rs", "numbers.rs",
            "options_modal.rs", "sequence_math.rs", "sequence_names.rs", "sequences.rs",
            "table.rs", "table_settings.rs", "table_view.rs", "trace.rs", "view.rs",
            "window.rs",
        }
        files = {path.name for path in SOURCE.glob("*.rs")}
        self.assertTrue(expected.issubset(files), expected - files)
        self.assertLess(len((SOURCE / "lib.rs").read_text().splitlines()), 50)

    def test_pure_core_does_not_depend_on_the_interface(self) -> None:
        for module in ["graph_math.rs", "numbers.rs", "sequence_math.rs", "sequence_names.rs"]:
            source = (SOURCE / module).read_text()
            with self.subTest(module=module):
                self.assertNotIn("graphite_ui", source)
                self.assertNotIn("librecalc_abi", source)

    def test_modules_remain_small_enough_to_review(self) -> None:
        oversized = {
            path.name: len(path.read_text().splitlines())
            for path in SOURCE.glob("*.rs")
            if len(path.read_text().splitlines()) > 260
        }
        self.assertEqual(oversized, {})

    def test_regression_guards_cover_the_fixed_behaviors(self) -> None:
        recurrence = (SOURCE / "sequence_math.rs").read_text()
        names = (SOURCE / "sequence_names.rs").read_text()
        initials = (SOURCE / "initials_modal.rs").read_text()
        options = (SOURCE / "options_modal.rs").read_text()
        self.assertIn("target - 1", recurrence)
        self.assertIn("format!(\"{name}n+{name}nm1\")", names)
        self.assertIn("values: [f64; 2]", (SOURCE / "model.rs").read_text())
        self.assertIn("state.sequences[sequence].initial = values", initials)
        self.assertIn("if row == labels.len() - 1", options)


if __name__ == "__main__":
    unittest.main()
