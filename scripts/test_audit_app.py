#!/usr/bin/env python3
"""Regression tests for the audit fixes in turmo_app_enhanced.py (Tk is stubbed: no window, no hardware).

Run:  .venv-win\\Scripts\\python.exe scripts\\test_audit_app.py

One test per bug. Each one fails on the code before its fix (checked by reverting the fix once).
"""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, ROOT)

import turmo_app_enhanced as app  # noqa: E402


class Var:
    def __init__(self, value=""):
        self.value = value

    def get(self):
        return self.value

    def set(self, value):
        self.value = value


class Widget:
    def __init__(self, state="normal"):
        self.state = state

    def config(self, state=None, **_):
        if state is not None:
            self.state = state


class TextStub:
    def __init__(self):
        self.text = []

    def insert(self, _index, s):
        self.text.append(s)

    def see(self, _index):
        pass


class FakeRoot:
    def __init__(self):
        self.calls = []

    def after(self, ms, callback=None):
        self.calls.append((ms, callback))

    def update(self):
        pass

    def update_idletasks(self):
        pass


def make_app():
    """A TurmoApp without Tk: only the attributes the code under test uses."""
    obj = app.TurmoApp.__new__(app.TurmoApp)
    obj.root = FakeRoot()
    obj.toast = mock.Mock()
    obj.status_var = Var()
    obj.port_var = Var("")
    obj.monitor_status_var = Var("Stopped")
    obj.start_btn = Widget("normal")
    obj.stop_btn = Widget("disabled")
    obj.log_text = TextStub()
    obj.port_override_var = Var("")
    obj.landscape_var = Var(False)
    obj.monitor_process = None
    obj._ignored_pids = set()
    obj.show_error = mock.Mock()
    obj.show_warning = mock.Mock()
    obj.show_info = mock.Mock()
    return obj


class TestSendTestImageRestart(unittest.TestCase):
    def test_monitor_restarted_when_another_monitor_blocks_the_test(self):
        # Bug 5: a running Monitor was stopped, then the early return left it stopped.
        obj = make_app()
        running = mock.Mock()
        running.poll.return_value = None
        obj.monitor_process = running
        obj.stop_monitor = mock.Mock(side_effect=lambda **_: setattr(obj, "monitor_process", None))
        obj.start_monitor = mock.Mock(name="start_monitor")
        obj._other_monitor_pids = mock.Mock(return_value=[4321])
        with mock.patch.object(app, "find_turmo_port", return_value="COM4"):
            obj.send_test_image()
        self.assertIn((500, obj.start_monitor), obj.root.calls)
        obj.show_warning.assert_called_once()

    def test_port_override_is_used_for_the_test_image(self):
        # Bug 6: send_test_image ignored the port override that start/stop/restart use.
        obj = make_app()
        obj.port_override_var = Var("COM9")
        obj._other_monitor_pids = mock.Mock(return_value=[])
        with mock.patch.object(app, "find_turmo_port", return_value="COM4"), \
                mock.patch.object(app.subprocess, "run",
                                  return_value=mock.Mock(returncode=0, stderr="", stdout="")) as run, \
                mock.patch("serial.Serial"):
            obj.send_test_image()
        cmd = run.call_args[0][0]
        self.assertIn("COM9", cmd)
        self.assertNotIn("COM4", cmd)


class TestImportSettingsRefresh(unittest.TestCase):
    def test_quick_panel_and_smooth_follow_the_imported_file(self):
        # Bug 7: import_settings did not set quick_panel_var and smooth_var.
        tmp = Path(tempfile.mkdtemp(prefix="turmo-audit-"))
        self.addCleanup(shutil.rmtree, tmp, True)
        current = tmp / "settings.json"
        current.write_text("{}", encoding="utf-8")
        source = tmp / "import.json"
        source.write_text("{}", encoding="utf-8")

        obj = make_app()
        obj.settings = mock.Mock()
        obj.settings.path.return_value = current
        new = mock.Mock(quick_panel=True, smooth_pages=False)
        new.units = {}
        new.widgets = {}
        obj.widget_vars = {}
        obj.color_gain_vars = {"r": Var(), "g": Var(), "b": Var()}
        for name in ("theme_var", "refresh_var", "gpu_index_var", "brightness_var", "color_correction_var",
                     "temp_unit_var", "clock_unit_var", "data_unit_var", "font_scale_var", "compact_var",
                     "quick_panel_var", "smooth_var", "startup_var"):
            setattr(obj, name, mock.Mock())
        obj.is_startup_enabled = mock.Mock(return_value=False)
        with mock.patch.object(app.filedialog, "askopenfilename", return_value=str(source)), \
                mock.patch.object(app.Settings, "check_file"), \
                mock.patch.object(app.Settings, "load", return_value=new), \
                mock.patch.object(app, "set_logging_enabled"), \
                mock.patch.object(app, "gain_values", return_value=(1, 1, 1)):
            obj.import_settings()
        obj.quick_panel_var.set.assert_called_once_with(True)
        obj.smooth_var.set.assert_called_once_with(False)


class TestRefreshPortStartButton(unittest.TestCase):
    def test_start_button_stays_disabled_while_running(self):
        # Bug 8: refresh_port always set Start to NORMAL, even while a Monitor runs.
        obj = make_app()
        obj.monitor_status_var = Var("Running")
        obj.start_btn = Widget("disabled")
        with mock.patch.object(app, "find_turmo_port", return_value="COM4"), \
                mock.patch.object(app, "scan_all_ports", return_value=[]):
            obj.refresh_port()
        self.assertEqual(obj.start_btn.state, "disabled")

    def test_start_button_enabled_when_stopped(self):
        obj = make_app()
        obj.start_btn = Widget("disabled")
        with mock.patch.object(app, "find_turmo_port", return_value="COM4"), \
                mock.patch.object(app, "scan_all_ports", return_value=[]):
            obj.refresh_port()
        self.assertEqual(obj.start_btn.state, "normal")


class TestForceKillNoWindow(unittest.TestCase):
    def test_taskkill_runs_without_a_console_window(self):
        # Bug 9: taskkill was started without CREATE_NO_WINDOW, unlike the other subprocess calls.
        obj = make_app()
        with mock.patch.object(app.subprocess, "run", return_value=mock.Mock(returncode=0)) as run:
            obj._force_kill_pid(1234)
        expected = subprocess.CREATE_NO_WINDOW if sys.platform == "win32" else 0
        self.assertEqual(run.call_args.kwargs.get("creationflags"), expected)


class TestToggleStartupOff(unittest.TestCase):
    def test_missing_run_entry_counts_as_already_off_and_key_is_closed(self):
        # Bug 10: DeleteValue on a missing entry raised FileNotFoundError, which showed an error and
        # flipped the switch back; the registry key was never closed.
        obj = make_app()
        obj.startup_var = Var(False)  # the user switched startup off
        obj.show_error = mock.Mock()
        key = object()
        with mock.patch("winreg.OpenKey", return_value=key), \
                mock.patch("winreg.DeleteValue", side_effect=FileNotFoundError), \
                mock.patch("winreg.CloseKey") as close:
            obj.toggle_startup()
        obj.show_error.assert_not_called()
        self.assertFalse(obj.startup_var.get())
        close.assert_called_once_with(key)


if __name__ == "__main__":
    unittest.main(verbosity=2)
