#!/usr/bin/env python3
"""Run the tests of the Twig components with the engine for run-time templates.

`cargo test` runs the templates that the build script compiled. This runs
the same tests with `twig::interpreter` (`TWIG_ENGINE=interpreter`, see
crates/ux-twig-component/tests/kernel.rs). Both engines must give what PHP gives.
Standard library only; Windows and Linux; runs from any directory. More
arguments go to `cargo test`.
"""
import os
from pathlib import Path
import subprocess
import sys

COMMAND = ("cargo", "test", "--locked", "-p", "symfony-ux-twig-component", "--all-features")


def main() -> int:
    return subprocess.run(
        [*COMMAND, *sys.argv[1:]],
        cwd=Path(__file__).resolve().parents[1],
        env={**os.environ, "TWIG_ENGINE": "interpreter"},
        check=False,
    ).returncode


if __name__ == "__main__":
    sys.exit(main())
