#!/usr/bin/env python3
"""Runtime logging must never raise, even when the logs folder cannot be created (v0.3.x audit).

Run:  .venv-win/Scripts/python.exe scripts/test_audit_logging.py
"""
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)

from scripts import runtime_logging  # noqa: E402


class LogsFolderCannotBeCreated(unittest.TestCase):
    def setUp(self):
        self._saved = runtime_logging._RUNTIME_LOG_FILE
        runtime_logging._RUNTIME_LOG_FILE = None
        self._tmp = tempfile.TemporaryDirectory()
        # A plain file where the LOCALAPPDATA folder should be: TURMO\logs cannot be created under it.
        blocker = Path(self._tmp.name) / "not_a_folder"
        blocker.write_text("x", encoding="utf-8")
        self._env = mock.patch.dict(os.environ, {"LOCALAPPDATA": str(blocker)})
        self._env.start()

    def tearDown(self):
        self._env.stop()
        runtime_logging._RUNTIME_LOG_FILE = self._saved
        self._tmp.cleanup()

    def test_log_runtime_does_not_raise_when_init_fails(self):
        runtime_logging.log_runtime("TEST", "NO_FOLDER", "must not raise")
        self.assertIsNone(runtime_logging.get_runtime_log_path())


if __name__ == "__main__":
    unittest.main()
