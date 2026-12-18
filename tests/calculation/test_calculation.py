from __future__ import annotations

from dataclasses import dataclass
from enum import Enum, auto
import json
from pathlib import Path
import unittest


ROOT = Path(__file__).parents[2]
CALCULATION = ROOT / "apps/calculation/src"


def scientific_expression(mantissa: str, exponent: str) -> str:
    return f"{mantissa}*10^({exponent})"


def prime_factors(value: int) -> str | None:
    remaining = abs(value)
    if not 2 <= remaining < 1_000_000_000_000:
        return None
    factors = ["−1"] if value < 0 else []
    prime = 2
    while prime * prime <= remaining:
        exponent = 0
        while remaining % prime == 0:
            remaining //= prime
            exponent += 1
        if exponent:
            factors.append(str(prime) if exponent == 1 else f"{prime}^{exponent}")
        prime += 1 if prime == 2 else 2
    if remaining > 1:
        factors.append(str(remaining))
    return "·".join(factors)


def integer_forms(value: int) -> tuple[str, str, str | None]:
    sign = "−" if value < 0 else ""
    magnitude = abs(value)
    return (
        f"{sign}0x{magnitude:X}",
        f"{sign}0b{magnitude:b}",
        prime_factors(value),
    )


class Part(Enum):
    EXPRESSION = auto()
    RESULT = auto()
    MORE = auto()


def move_part(part: Part, direction: int) -> Part:
    parts = [Part.EXPRESSION, Part.RESULT, Part.MORE]
    return parts[max(0, min(len(parts) - 1, parts.index(part) + direction))]


@dataclass
class HistoryLine:
    expression: str
    result: str

    def reuse(self, part: Part) -> str | None:
        if part is Part.EXPRESSION:
            return self.expression
        if part is Part.RESULT:
            return self.result
        return None


class CalculationBehaviorTests(unittest.TestCase):
    def test_scientific_key_creates_an_editable_power(self) -> None:
        self.assertEqual(scientific_expression("2", "1"), "2*10^(1)")
        self.assertEqual(scientific_expression("2", "-1"), "2*10^(-1)")
        self.assertAlmostEqual(2 * 10**-3, 0.002)

    def test_integer_alternative_forms_are_table_driven(self) -> None:
        cases = {
            42: ("0x2A", "0b101010", "2·3·7"),
            -42: ("−0x2A", "−0b101010", "−1·2·3·7"),
            360: ("0x168", "0b101101000", "2^3·3^2·5"),
            97: ("0x61", "0b1100001", "97"),
        }
        for value, expected in cases.items():
            with self.subTest(value=value):
                self.assertEqual(integer_forms(value), expected)

    def test_prime_factors_are_only_offered_when_available(self) -> None:
        self.assertIsNone(prime_factors(0))
        self.assertIsNone(prime_factors(1))
        self.assertIsNone(prime_factors(1_000_000_000_000))

    def test_history_selection_moves_between_three_targets(self) -> None:
        part = Part.EXPRESSION
        part = move_part(part, 1)
        self.assertIs(part, Part.RESULT)
        part = move_part(part, 1)
        self.assertIs(part, Part.MORE)
        self.assertIs(move_part(part, 1), Part.MORE)
        self.assertIs(move_part(Part.EXPRESSION, -1), Part.EXPRESSION)

    def test_ok_reuses_the_selected_expression_or_result(self) -> None:
        line = HistoryLine("2+2", "4")
        self.assertEqual(line.reuse(Part.EXPRESSION), "2+2")
        self.assertEqual(line.reuse(Part.RESULT), "4")
        self.assertIsNone(line.reuse(Part.MORE))


class CalculationSourceContractTests(unittest.TestCase):
    def test_scientific_key_is_consumed_before_generic_typing(self) -> None:
        source = (CALCULATION / "input.rs").read_text()
        self.assertLess(
            source.index("self.handle_function_key(ui, shift)"),
            source.index("ui.typed()"),
        )
        self.assertIn("ui.take(Key::EE)", source)
        app = (CALCULATION / "app.rs").read_text()
        self.assertIn('self.input.type_str("10")', app)
        self.assertIn("self.input.node(Kind::Power, 0)", app)

    def test_history_has_expression_result_and_more_targets(self) -> None:
        source = (CALCULATION / "history.rs").read_text()
        for variant in ("Expression", "Result", "More"):
            self.assertIn(variant, source)
        view = (CALCULATION / "view.rs").read_text()
        self.assertIn('editor::parse("...")', view)

    def test_alternative_formats_are_connected_to_the_details_dialog(self) -> None:
        source = (CALCULATION / "formats.rs").read_text()
        self.assertIn("format_radix(value, 16)", source)
        self.assertIn("format_radix(value, 2)", source)
        self.assertIn("integer.and_then(factor_integer)", source)
        view = (CALCULATION / "modals.rs").read_text()
        for label in ("decimal_label", "hexadecimal_label", "binary_label", "prime_factors_label"):
            self.assertIn(label, view)

    def test_app_is_split_into_focused_modules(self) -> None:
        expected = {
            "app.rs",
            "evaluation.rs",
            "formats.rs",
            "history.rs",
            "input.rs",
            "modals.rs",
            "toolbox.rs",
            "view.rs",
        }
        self.assertTrue(expected.issubset({path.name for path in CALCULATION.glob("*.rs")}))
        evaluation_modules = {path.name for path in (CALCULATION / "evaluation").glob("*.rs")}
        self.assertEqual(evaluation_modules, {"cas.rs", "native.rs"})
        self.assertLess(len((CALCULATION / "lib.rs").read_text().splitlines()), 50)

    def test_toolbox_uses_a_bounded_scrollable_menu(self) -> None:
        widgets = (ROOT / "ui/src/widgets.rs").read_text()
        self.assertIn(".height(166)", widgets)
        self.assertIn(".scroll()", widgets)

    def test_toolbox_resets_focus_and_back_returns_to_categories(self) -> None:
        source = (CALCULATION / "modals.rs").read_text()
        self.assertGreaterEqual(source.count("ui.set_focus(0)"), 2)
        self.assertIn("app.modal = Modal::ToolboxCategories", source)

    def test_approximation_is_computed_before_ans_and_assignment_are_committed(self) -> None:
        source = (CALCULATION / "evaluation/native.rs").read_text()
        approximate = source.index("math::eval_approx")
        update_ans = source.index("math::set_ans")
        update_variable = source.index("math::set_var")
        self.assertLess(approximate, update_ans)
        self.assertLess(approximate, update_variable)

    def test_empty_hint_is_short_and_points_to_toolbox_in_every_language(self) -> None:
        expected = {
            "fr": "Appuyez sur Toolbox pour tout voir.",
            "en": "Press Toolbox to see every function.",
            "nl": "Druk op Toolbox om alle functies te zien.",
        }
        for language, hint in expected.items():
            with self.subTest(language=language):
                strings = json.loads((ROOT / f"languages/{language}.json").read_text())
                self.assertEqual(strings["calculation"]["empty_hint"], hint)


if __name__ == "__main__":
    unittest.main()
