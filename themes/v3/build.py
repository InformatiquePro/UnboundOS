#!/usr/bin/env python3
"""Build an LCTH v3 theme from anywhere in the repository."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.theme_builder import build  # noqa: E402


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("-o", "--output", type=Path)
    arguments = parser.parse_args()
    result = build(arguments.manifest, arguments.output)
    print(f"Built {result} ({result.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
