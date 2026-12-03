#!/usr/bin/env python3
"""Widget audit (v0.3.x): one redraw per user action, and two bugs that showed after a widget was destroyed.
Skipped when no display is available.

Run:  .venv-win\\Scripts\\python.exe scripts\\test_audit_widgets.py
"""
import os
import sys
import tkinter as tk
import unittest
from types import SimpleNamespace

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, ROOT)

from scripts import gui_widgets as gw  # noqa: E402

FONT = ("Segoe UI", 10)


class AuditWidgetTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        try:
            cls.root = tk.Tk()
        except tk.TclError as e:
            raise unittest.SkipTest(f"no display: {e}")
        cls.root.geometry("+40+40")

    @classmethod
    def tearDownClass(cls):
        cls.root.destroy()

    def _show(self, widget):
        widget.pack()
        self.root.update()
        return widget

    def _redraws(self, widget, action):
        """How many times `action` redraws `widget` (counted on the instance, so the class is untouched)."""
        calls = []
        real = widget._redraw
        widget._redraw = lambda *a, **k: (calls.append(1), real(*a, **k))[1]
        try:
            action()
        finally:
            del widget._redraw
        return len(calls)

    # item 2: a user action redraws once; the bound variable's trace does that redraw
    def test_segmented_choice_with_a_variable_redraws_once_and_fires_command_once(self):
        var, picked = tk.StringVar(value="a"), []
        seg = self._show(gw.Segmented(self.root, ["a", "b", "c"], "a", picked.append, "#0B0E14", FONT, variable=var))
        n = self._redraws(seg, lambda: seg._choose("b"))
        self.assertEqual((n, var.get(), picked), (1, "b", ["b"]))

    def test_switch_toggle_with_a_variable_redraws_once_and_fires_command_once(self):
        var, seen = tk.BooleanVar(value=False), []
        sw = self._show(gw.Switch(self.root, False, seen.append, "#0B0E14", variable=var))
        n = self._redraws(sw, lambda: sw._release(SimpleNamespace(x=10, y=10)))
        self.assertEqual((n, var.get(), seen), (1, True, [True]))

    def test_slider_drag_with_a_variable_redraws_once_and_fires_command_once(self):
        var, values = tk.IntVar(value=10), []
        sl = self._show(gw.Slider(self.root, 0, 100, 10, values.append, "#0B0E14", variable=var, step=5, width=224))
        n = self._redraws(sl, lambda: sl._user_set(60))
        self.assertEqual((n, var.get(), values), (1, 60, [60]))

    def test_select_pick_with_a_variable_redraws_once_and_fires_command_once(self):
        var, picked = tk.StringVar(value="COM3"), []
        sel = self._show(gw.Select(self.root, ["COM3", "COM4"], "COM3", picked.append, "#0B0E14", FONT, variable=var))
        n = self._redraws(sel, lambda: sel._pick("COM4"))
        self.assertEqual((n, var.get(), picked), (1, "COM4", ["COM4"]))

    def test_user_actions_without_a_variable_still_redraw_once(self):
        seg = self._show(gw.Segmented(self.root, ["a", "b"], "a", None, "#0B0E14", FONT))
        sw = self._show(gw.Switch(self.root, False, None, "#0B0E14"))
        sl = self._show(gw.Slider(self.root, 0, 100, 10, None, "#0B0E14", step=5, width=224))
        sel = self._show(gw.Select(self.root, ["COM3", "COM4"], "COM3", None, "#0B0E14", FONT))
        self.assertEqual(self._redraws(seg, lambda: seg._choose("b")), 1)
        self.assertEqual(self._redraws(sw, lambda: sw._release(SimpleNamespace(x=10, y=10))), 1)
        self.assertEqual(self._redraws(sl, lambda: sl._user_set(60)), 1)
        self.assertEqual(self._redraws(sel, lambda: sel._pick("COM4")), 1)

    # bug: the app-wide MouseWheel handler ran on a ScrollFrame that a closed modal had destroyed
    def test_scrollframe_wheel_after_destroy_does_not_raise(self):
        sf = self._show(gw.ScrollFrame(self.root, "#000000"))
        sf.destroy()
        sf._wheel(SimpleNamespace(x_root=0, y_root=0, delta=120))

    # bug: a held Stepper button kept re-arming its repeat after the Stepper was destroyed
    def test_stepper_cancels_its_repeat_when_destroyed_while_held(self):
        def pending():  # Tk's queue of after() jobs
            return len(self.root.tk.splitlist(self.root.tk.call("after", "info")))
        var = tk.IntVar(value=0)
        st = self._show(gw.Stepper(self.root, var, 0, 100, "#0B0E14", FONT))
        st._press(SimpleNamespace(y=0))  # one step now, the repeat job queued
        queued = pending()
        st.destroy()
        self.assertEqual(pending(), queued - 1)  # the repeat job is gone, not left to fire at a dead widget


if __name__ == "__main__":
    unittest.main(verbosity=2)
