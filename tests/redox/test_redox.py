"""Compile the real Redox engine and enforce its modular architecture."""

from __future__ import annotations

from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
SOURCE = ROOT / "apps/redox/src"
HARNESS = Path(__file__).with_name("engine_harness.rs")


class RedoxEngineTests(unittest.TestCase):
    def test_real_rust_engine_handles_user_input_matrix(self) -> None:
        with tempfile.TemporaryDirectory(prefix="librecalc-redox-tests-") as temporary:
            binary = Path(temporary) / "redox-engine-tests"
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


class RedoxArchitectureTests(unittest.TestCase):
    def test_application_is_split_by_responsibility(self) -> None:
        expected = {
            "analysis.rs", "app.rs", "balance.rs", "editor.rs", "equation.rs",
            "error.rs", "formula.rs", "half_reaction.rs", "math_bridge.rs", "model.rs",
            "modals.rs", "normalize.rs", "presets.rs", "view.rs",
        }
        files = {path.name for path in SOURCE.glob("*.rs")}
        self.assertTrue(expected.issubset(files), expected - files)
        self.assertLess(len((SOURCE / "lib.rs").read_text().splitlines()), 50)

    def test_engine_is_independent_from_the_user_interface(self) -> None:
        modules = {
            "analysis.rs", "balance.rs", "equation.rs", "error.rs", "formula.rs",
            "half_reaction.rs", "model.rs", "normalize.rs",
        }
        for module in modules:
            source = (SOURCE / module).read_text()
            with self.subTest(module=module):
                self.assertNotIn("graphite_ui", source)
                self.assertNotIn("librecalc_abi", source)
                self.assertNotIn("crate::strings", source)

    def test_modules_remain_small_enough_to_review(self) -> None:
        oversized = {
            path.name: len(path.read_text().splitlines())
            for path in SOURCE.glob("*.rs")
            if len(path.read_text().splitlines()) > 260
        }
        self.assertEqual(oversized, {})

    def test_ui_starts_empty_and_exact_solver_is_shared(self) -> None:
        app = (SOURCE / "app.rs").read_text()
        bridge = (SOURCE / "math_bridge.rs").read_text()
        balance = (SOURCE / "balance.rs").read_text()
        self.assertIn('EquationEditor::new("")', app)
        self.assertNotIn("C3H8 + O2 -> CO2 + H2O", app)
        self.assertIn("librecalc_math::solve_positive_integer_nullspace", bridge)
        self.assertIn("solve_positive_integer_nullspace", balance)
        self.assertFalse((SOURCE / "fraction.rs").exists())


if __name__ == "__main__":
    unittest.main()
