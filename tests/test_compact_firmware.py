"""Build-contract tests for the compact external firmware profile."""

from __future__ import annotations

from pathlib import Path
import subprocess
import tomllib
import unittest


ROOT = Path(__file__).parents[1]


class CompactFirmwareBuildTests(unittest.TestCase):
    def test_external_firmware_has_a_separate_minimum_size_profile(self) -> None:
        cargo = tomllib.loads((ROOT / "Cargo.toml").read_text())
        self.assertEqual(cargo["profile"]["release"]["opt-level"], "s")
        self.assertEqual(cargo["profile"]["firmware"]["inherits"], "release")
        self.assertEqual(cargo["profile"]["firmware"]["opt-level"], "z")

    def test_make_dev_variants_keep_sensitive_images_on_release(self) -> None:
        for goals in (["dev"], ["all", "dev"]):
            with self.subTest(goals=goals):
                result = subprocess.run(
                    ["make", "-n", *goals],
                    cwd=ROOT,
                    text=True,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.STDOUT,
                    timeout=10,
                )
                self.assertEqual(result.returncode, 0, result.stdout)
                self.assertIn(
                    "cargo build --release --package librecalc-bootloader",
                    result.stdout,
                )
                self.assertIn(
                    "cargo build --profile firmware --package graphite-ui-library",
                    result.stdout,
                )
                self.assertIn("--features librecalc-settings/dev", result.stdout)
                self.assertIn(
                    "cargo build --release --package librecalc-kernel --features dev",
                    result.stdout,
                )
                self.assertIn(
                    "cp target/thumbv7em-none-eabihf/release/librecalc-kernel",
                    result.stdout,
                )

    def test_large_clock_font_contains_every_character_it_can_display(self) -> None:
        build_script = (ROOT / "ui/build.rs").read_text()
        self.assertIn(
            'const DISPLAY_CHARACTERS: &str = "0123456789:.?";', build_script
        )
        self.assertIn("character_map.contains('?')", build_script)

        clock = (ROOT / "apps/clock/src/lib.rs").read_text()
        self.assertIn('format!("{h:02}:{m:02}:{s:02}")', clock)
        self.assertIn(
            'format!("{mins:02}:{secs:02}.{hundredths:02}")', clock
        )


if __name__ == "__main__":
    unittest.main()
