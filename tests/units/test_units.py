"""Compile and execute the Units engine plus its architectural checks."""

from __future__ import annotations

from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[2]
UNITS_SOURCE = ROOT / "apps/units/src"
HARNESS = Path(__file__).with_name("engine_harness.rs")


class UnitsEngineTests(unittest.TestCase):
    def test_real_rust_engine_accepts_all_user_cases(self) -> None:
        with tempfile.TemporaryDirectory(prefix="librecalc-units-tests-") as temporary:
            binary = Path(temporary) / "units-engine-tests"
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


class UnitsArchitectureTests(unittest.TestCase):
    def test_application_is_split_by_responsibility(self) -> None:
        expected = {
            "app.rs",
            "catalog.rs",
            "conversion.rs",
            "dimension.rs",
            "engine.rs",
            "error.rs",
            "formatting.rs",
            "lexer.rs",
            "modals.rs",
            "normalize.rs",
            "parser.rs",
            "presets.rs",
            "request.rs",
            "strings.rs",
            "unit_parser.rs",
            "view.rs",
        }
        files = {path.name for path in UNITS_SOURCE.glob("*.rs")}
        self.assertTrue(expected.issubset(files), expected - files)
        self.assertLess(len((UNITS_SOURCE / "lib.rs").read_text().splitlines()), 40)

    def test_engine_and_ui_remain_decoupled(self) -> None:
        engine_modules = {
            "catalog.rs",
            "conversion.rs",
            "dimension.rs",
            "engine.rs",
            "error.rs",
            "formatting.rs",
            "lexer.rs",
            "normalize.rs",
            "parser.rs",
            "request.rs",
            "unit_parser.rs",
        }
        for module in engine_modules:
            source = (UNITS_SOURCE / module).read_text()
            with self.subTest(module=module):
                self.assertNotIn("graphite_ui", source)
                self.assertNotIn("librecalc_abi", source)

    def test_modules_stay_small_enough_to_review(self) -> None:
        oversized = {
            path.name: len(path.read_text().splitlines())
            for path in UNITS_SOURCE.glob("*.rs")
            if len(path.read_text().splitlines()) > 260
        }
        self.assertEqual(oversized, {})


if __name__ == "__main__":
    unittest.main()
