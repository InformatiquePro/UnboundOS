"""Regression checks for the constrained N0120 Python runtime."""

from pathlib import Path
import unittest


ROOT = Path(__file__).parents[2]


class PythonRuntimeSourceTests(unittest.TestCase):
    def test_runtime_uses_one_small_contiguous_allocation(self):
        source = (ROOT / "apps/python/src/port.rs").read_text()
        self.assertIn("const HEAP_SIZE: usize = 40 * 1024;", source)
        self.assertIn("const STACK_SIZE: usize = 12 * 1024;", source)
        self.assertEqual(source.count("librecalc_abi::alloc(RUNTIME_SIZE as u32)"), 1)
        self.assertNotIn("librecalc_abi::alloc(HEAP_SIZE as u32)", source)
        self.assertNotIn("librecalc_abi::alloc(STACK_SIZE as u32)", source)

    def test_web_and_kernel_accept_hyphenated_script_names(self):
        web = (ROOT / "web/usb.js").read_text()
        kernel = (ROOT / "kernel/src/usb.rs").read_text()
        self.assertIn("A-Za-z0-9_-]{0,39}", web)
        self.assertIn("*byte == b'-'", kernel)
        scripts = (ROOT / "apps/python/src/scripts.rs").read_text()
        self.assertIn("c == '-'", scripts)
        self.assertIn("hello-world.py", (ROOT / "tests/usb_transfer/test_transfer.py").read_text())


if __name__ == "__main__":
    unittest.main()
