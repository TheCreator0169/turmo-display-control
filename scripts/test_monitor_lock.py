#!/usr/bin/env python3
"""Single-instance lock tests for the Monitor (no hardware, no real lock file).

Run:  .venv-win\Scripts\python.exe scripts\test_monitor_lock.py

The lock holder of a frozen build is named TURMO-Monitor.exe, not python.exe. A live
holder must keep the lock, or a second Monitor takes it over.
"""
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

import scripts.turmo_runtime as rt  # noqa: E402


class LockHolder(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.lock = self.tmp / "monitor.lock"
        self.lock.write_text("4242")
        self.patch = mock.patch.object(rt, "_lock_path", return_value=self.lock)
        self.patch.start()

    def tearDown(self):
        self.patch.stop()
        for f in self.tmp.glob("*"):
            f.unlink()
        self.tmp.rmdir()

    def _holder(self, name, cmdline=("python.exe", "scripts/turmo_runtime.py")):
        proc = mock.Mock()
        proc.name.return_value = name
        proc.cmdline.return_value = list(cmdline)
        return mock.patch("psutil.pid_exists", return_value=True), \
            mock.patch("psutil.Process", return_value=proc)

    def test_frozen_monitor_holder_keeps_the_lock(self):
        p1, p2 = self._holder("TURMO-Monitor.exe")
        with p1, p2:
            self.assertFalse(rt._acquire_lock())
        self.assertEqual(self.lock.read_text(), "4242")

    def test_source_python_holder_keeps_the_lock(self):
        p1, p2 = self._holder("python.exe")
        with p1, p2:
            self.assertFalse(rt._acquire_lock())

    def test_other_python_with_a_reused_pid_is_a_stale_lock(self):
        p1, p2 = self._holder("python.exe", ("python.exe", "some_other_tool.py"))
        with p1, p2:
            self.assertTrue(rt._acquire_lock())

    def test_unrelated_process_is_a_stale_lock(self):
        p1, p2 = self._holder("notepad.exe")
        with p1, p2:
            self.assertTrue(rt._acquire_lock())
        self.assertEqual(self.lock.read_text(), str(os.getpid()))


class StaleLockRace(unittest.TestCase):
    def test_two_monitors_on_a_stale_lock_do_not_both_win(self):
        """Two Monitors start at once on a leftover lock: exactly one may take it (the other used to delete the winner's lock)."""
        tmp = Path(tempfile.mkdtemp())
        lock = tmp / "monitor.lock"
        proc = mock.Mock()
        proc.name.return_value = "python.exe"
        proc.cmdline.return_value = ["python.exe", "turmo_runtime.py"]
        wins = []
        with mock.patch.object(rt, "_lock_path", return_value=lock),                 mock.patch("psutil.pid_exists", side_effect=lambda pid: pid != 4242),                 mock.patch("psutil.Process", return_value=proc),                 mock.patch.object(rt.os, "getpid", side_effect=threading.get_ident):
            for _ in range(200):
                lock.write_text("4242")
                barrier, results = threading.Barrier(2), []

                def run():
                    barrier.wait()
                    results.append(rt._acquire_lock())
                threads = [threading.Thread(target=run) for _ in range(2)]
                for t in threads:
                    t.start()
                for t in threads:
                    t.join()
                wins.append(sum(results))
        lock.unlink(missing_ok=True)
        tmp.rmdir()
        self.assertEqual(set(wins), {1})


class SourceImports(unittest.TestCase):
    def test_script_start_can_import_the_scripts_package(self):
        # `python scripts/turmo_runtime.py` puts only scripts/ on the path; the render path imports `from scripts import ...`
        code = "import sys; sys.path.insert(0, sys.argv[1]); import turmo_runtime; from scripts import shape_icons"
        with tempfile.TemporaryDirectory() as elsewhere:
            run = subprocess.run([sys.executable, "-c", code, str(HERE)], cwd=elsewhere, capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stderr[-600:])


if __name__ == "__main__":
    unittest.main(verbosity=2)
