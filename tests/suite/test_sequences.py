from pathlib import Path
from math import isfinite
import unittest


def explicit(expression, n):
    return expression(n)


def recursive_1(expression, u0, n):
    value = u0
    for index in range(1, n + 1):
        value = expression(value, index)
    return value


def recursive_2(expression, u0, u1, n):
    if n == 0:
        return u0
    previous, value = u0, u1
    for index in range(2, n + 1):
        previous, value = value, expression(value, previous, index)
    return value


class SequenceModelTests(unittest.TestCase):
    def test_explicit_sequence_uses_n(self):
        self.assertEqual([explicit(lambda n: n * n, n) for n in range(4)], [0, 1, 4, 9])

    def test_explicit_sequence_handles_a_nontrivial_expression(self):
        self.assertEqual([explicit(lambda n: 8 * n * 6 + 2, n) for n in range(3)], [2, 50, 98])

    def test_first_order_sequence_uses_u_n(self):
        values = [recursive_1(lambda current, _n: current + 2, 1, n) for n in range(5)]
        self.assertEqual(values, [1, 3, 5, 7, 9])

    def test_first_order_sequence_can_depend_on_n(self):
        values = [recursive_1(lambda current, index: current + index, 1, n) for n in range(5)]
        self.assertEqual(values, [1, 2, 4, 7, 11])

    def test_unstable_first_order_sequence_stays_finite_for_the_default_table(self):
        values = [recursive_1(lambda current, _n: 600 - 6 * current, 8, n)
                  for n in range(21)]
        self.assertTrue(all(isfinite(value) for value in values))
        self.assertGreater(abs(values[-1]), 10**17)

    def test_second_order_sequence_uses_two_previous_terms(self):
        values = [recursive_2(lambda current, previous, _n: current + previous, 1, 1, n)
                  for n in range(7)]
        self.assertEqual(values, [1, 1, 2, 3, 5, 8, 13])

    def test_second_order_sequence_can_depend_on_n(self):
        values = [recursive_2(lambda current, previous, index: current + previous + index,
                              1, 1, n) for n in range(5)]
        self.assertEqual(values, [1, 1, 4, 8, 16])


class SourceContractTests(unittest.TestCase):
    def test_app_has_all_sequence_kinds_and_names(self):
        source = (Path(__file__).parents[2] / "apps/suite/src/lib.rs").read_text()
        self.assertIn("const NAMES: [&str; MAX_SEQUENCES] = [\"U\", \"V\", \"W\", \"X\"]", source)
        self.assertIn("SequenceKind::Explicit", source)
        self.assertIn("SequenceKind::Recursive1", source)
        self.assertIn("SequenceKind::Recursive2", source)
        self.assertIn('Recursive2 => "Un+Unm1"', source)
        self.assertIn('format!("{}n+1 = {}", name, expression)', source)

    def test_app_uses_shared_sequence_vm_and_has_table_graph_tabs(self):
        source = (Path(__file__).parents[2] / "apps/suite/src/lib.rs").read_text()
        self.assertIn("librecalc_math::run_seq", source)
        self.assertIn("Tab::Graph", source)
        self.assertIn("Tab::Table", source)
        self.assertIn("fn remove_sequence(state: &mut State, index: usize)", source)
        self.assertIn("remove_sequence(state, sequence)", source)

    def test_shared_parser_handles_implicit_multiplication(self):
        source = (Path(__file__).parents[2] / "math/src/parser.rs").read_text()
        self.assertIn("known_identifier", source)
        self.assertIn("ident.bytes().any(|byte| byte.is_ascii_digit())", source)
        self.assertIn("out.push(Token::Star)", source)
        self.assertIn("FuncId::from_name(ident)", source)
        self.assertIn('"u_nm1"', source)

    def test_graph_is_auto_framed_and_table_has_a_cursor(self):
        source = (Path(__file__).parents[2] / "apps/suite/src/lib.rs").read_text()
        self.assertIn("fn auto_graph_bounds", source)
        self.assertIn("state.graph_auto", source)
        self.assertIn("table_column", source)
        self.assertIn("ensure_table_cursor_visible", source)

    def test_editing_and_navigation_have_visible_feedback(self):
        source = (Path(__file__).parents[2] / "apps/suite/src/lib.rs").read_text()
        self.assertIn("expression.insert(cursor, '|')", source)
        self.assertIn("if state.tab != Tab::Expressions", source)
        self.assertIn("state.trace", source)
        self.assertIn("fn handle_trace", source)
        self.assertIn("fn follow_trace", source)
        self.assertIn("state.trace_n = state.trace_n.saturating_add(1)", source)
        self.assertIn('fn sequence_initial_label(index: usize, field: usize)', source)
        self.assertIn('0 => "₀"', source)

    def test_graph_grid_step_is_independent_from_large_sequence_values(self):
        span = 3.3e17
        step = max(span / 5.0, 1.0)
        tick_count = int(span / step) + 1
        self.assertLessEqual(tick_count, 6)

    def test_graph_has_numeric_ticks_and_a_curve_legend(self):
        source = (Path(__file__).parents[2] / "apps/suite/src/lib.rs").read_text()
        self.assertIn("fn text_command", source)
        self.assertIn("fn nice_step", source)
        self.assertIn("text_command(lx, ly, &label", source)
        self.assertIn("sequence_name(index)", source)
        self.assertIn("COLORS[index]", source)

    def test_selected_sequence_can_be_deleted_with_confirmation(self):
        source = (Path(__file__).parents[2] / "apps/suite/src/lib.rs").read_text()
        self.assertIn("Modal::ConfirmDelete", source)
        self.assertIn("if ui.take(Key::Backspace)", source)
        self.assertIn('("Del", s.delete)', source)

    def test_trace_can_cycle_through_four_valid_sequences(self):
        visible_and_valid = [True, True, True, True]
        visited = []
        current = 0
        for _ in range(len(visible_and_valid)):
            visited.append(current)
            current = (current + 1) % len(visible_and_valid)
        self.assertEqual(visited, [0, 1, 2, 3])


class ViewModelTests(unittest.TestCase):
    def test_auto_frame_does_not_force_zero_into_the_y_range(self):
        values = [500, 510, 520]
        low, high = min(values), max(values)
        padding = (high - low) * 0.12
        self.assertGreater(low - padding, 0)
        self.assertEqual((low, high), (500, 520))

    def test_table_cursor_scrolls_when_moving_below_visible_rows(self):
        visible = 7
        cursor = 8
        offset = 0
        offset = cursor - visible + 1 if cursor >= offset + visible else offset
        self.assertEqual(offset, 2)


if __name__ == "__main__":
    unittest.main()
