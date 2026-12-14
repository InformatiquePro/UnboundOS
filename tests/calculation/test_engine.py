"""Run the real native evaluator and Eigenmath backend on the host."""

from __future__ import annotations

from pathlib import Path
import subprocess
import unittest


ROOT = Path(__file__).parents[2]


def rust_host() -> str:
    details = subprocess.run(
        ["rustc", "-vV"],
        cwd=ROOT,
        check=True,
        text=True,
        stdout=subprocess.PIPE,
    ).stdout
    for line in details.splitlines():
        if line.startswith("host: "):
            return line.removeprefix("host: ")
    raise AssertionError("rustc did not report its host target")


class CalculationEngineTests(unittest.TestCase):
    def run_package_tests(self, package: str) -> None:
        result = subprocess.run(
            [
                "cargo",
                "test",
                "--package",
                package,
                "--target",
                rust_host(),
                "--",
                "--test-threads=1",
            ],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=180,
        )
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_real_native_calculator_engine(self) -> None:
        self.run_package_tests("librecalc-math")

    def test_real_eigenmath_engine_and_every_symbolic_toolbox_command(self) -> None:
        self.run_package_tests("librecalc-eigenmath")


if __name__ == "__main__":
    unittest.main()
