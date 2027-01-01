"""Regression tests for the Statistics app's navigation contract."""

from __future__ import annotations

from pathlib import Path
import unittest


ROOT = Path(__file__).parents[2]
SOURCE = ROOT / "apps/statistics/src/lib.rs"


class StatisticsNavigationTests(unittest.TestCase):
    def test_back_exits_after_leaving_the_editing_layer(self) -> None:
        source = SOURCE.read_text()
        inactive_layer = source.index("if !self.tabs.active")
        next_layer = source.index("let series = self.selected", inactive_layer)
        inactive_code = source[inactive_layer:next_layer]

        self.assertIn("if ui.take(Key::Back)", inactive_code)
        self.assertIn("ui.exit(0)", inactive_code)

    def test_active_layer_still_handles_back_without_exiting(self) -> None:
        source = SOURCE.read_text()
        active_start = source.index("let series = self.selected")
        active_end = source.index("fn last_row", active_start)
        active_code = source[active_start:active_end]

        self.assertIn("self.tabs.active = false", active_code)
        self.assertNotIn("ui.exit(0)", active_code)


if __name__ == "__main__":
    unittest.main()
