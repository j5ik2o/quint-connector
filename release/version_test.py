#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Test release/version.py on a copy of the files that it changes."""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class VersionTest(unittest.TestCase):
    def setUp(self) -> None:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        tracked = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, check=True, capture_output=True, text=True)
        for name in filter(None, tracked.stdout.split("\0")):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / name, self.root / name, follow_symlinks=False)

    def run_script(self, *args: str) -> subprocess.CompletedProcess[str]:
        script = self.root / "release/version.py"
        return subprocess.run([sys.executable, script, *args], capture_output=True, text=True, encoding="utf-8")

    def test_a_version_is_written_into_all_files(self) -> None:
        for version in ["0.2.0", "10.20.30", "1.0.0-rc.1", "1.0.0-0", "1.0.0-10", "1.0.0-1a", "1.0.0-01a.x-y"]:
            with self.subTest(version):
                self.assertEqual(self.run_script(version).stdout, f"{version}\n")
                self.assertEqual(self.run_script().stdout, f"{version}\n")

    def test_another_text_is_refused_and_changes_nothing(self) -> None:
        before = self.run_script().stdout
        for text in [
            *["", "1.2", "1.2.3.4", "v1.2.3", "1.2.3\n", "01.2.3", "1.02.3", "1.2.03", "٣.0.0", "1.2.3-٣"],
            *["0.2.0-", "0.2.0-a..b", "0.2.0-.a", "0.2.0-a.", "0.2.0-01", "0.2.0-a.00", "0.2.0-a_b", "0.2.0+a"],
        ]:
            with self.subTest(text):
                result = self.run_script(text)
                self.assertEqual((result.returncode, result.stderr), (1, f"{text} is not a version\n"))
                self.assertEqual(self.run_script().stdout, before)


unittest.main()
