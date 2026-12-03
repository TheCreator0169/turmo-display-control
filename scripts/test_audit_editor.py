#!/usr/bin/env python3
"""Theme Editor audit regressions (no hardware; the Tk window is only used by the colour-picker test).

Run:  .venv-win\\Scripts\\python.exe scripts\\test_audit_editor.py

Checks:
  * after a load or an import the selection is cleared and the properties panel is rebuilt (no stale widget);
  * picking a colour for one property does not also overwrite `color`;
  * a duplicated widget is kept on the screen like a dragged one (keep_inside).
"""
import json
import os
import shutil
import sys
import tempfile
import tkinter as tk
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, ROOT)

import turmo_app_enhanced as app  # noqa: E402

te = sys.modules[app.ThemeEditor.__module__]


def _editor(root):
    ed = app.ThemeEditor.__new__(app.ThemeEditor)
    ed.app = mock.Mock()
    ed.theme_name, ed._named, ed._shown, ed._stash = "demo", "demo", "landscape", {}
    ed._pending_palette = None
    ed.name_var = mock.Mock()
    ed.name_var.get.return_value = "demo"
    ed.palette = mock.Mock()
    ed.current_orientation = lambda: ed._shown
    ed.redraw_canvas = mock.Mock()
    ed.update_properties_panel = mock.Mock()
    ed.load_palette = mock.Mock(return_value=None)
    ed.selected_widget = None
    ed.widgets = []
    return ed


class SelectionAfterLoad(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="turmo-audit-load-"))
        self.addCleanup(shutil.rmtree, self.root, True)
        for name, o in (("demo", "landscape"), ("demo-320x480", "portrait")):
            d = self.root / "themes" / name
            d.mkdir(parents=True)
            (d / "theme.json").write_text(json.dumps({"widgets": [{"type": "clock", "id": "clock", "x": 1, "y": 2}]}),
                                          encoding="utf-8")
        p = mock.patch.object(te, "DATA_ROOT", self.root)
        p.start()
        self.addCleanup(p.stop)

    def test_load_clears_selection_of_the_old_layout(self):
        ed = _editor(self.root)
        old = te.WidgetConfig(id="old", type="text", x=0, y=0)
        ed.widgets, ed.selected_widget = [old], old
        ed.current_orientation = lambda: "portrait"  # the layout switched to the other orientation
        ed.load_current_theme()
        self.assertIsNone(ed.selected_widget)
        ed.update_properties_panel.assert_called()
        self.assertNotIn(old, ed.widgets)

    def test_import_clears_selection_of_the_old_layout(self):
        ed = _editor(self.root)
        old = te.WidgetConfig(id="old", type="text", x=0, y=0)
        ed.widgets, ed.selected_widget = [old], old
        src = self.root / "pick.json"
        src.write_text(json.dumps({"widgets": [{"type": "clock", "id": "clock", "x": 5, "y": 5}]}), encoding="utf-8")
        ed._suggest_name = lambda base: base
        ed.app.toast = mock.Mock()
        with mock.patch.object(te, "filedialog", mock.Mock(askopenfilename=lambda **_: str(src))):
            ed.import_json()
        self.assertIsNone(ed.selected_widget)
        ed.update_properties_panel.assert_called()
        ed.widgets = []  # what Delete would do next: nothing to remove, no ValueError
        ed.delete_selected_widget()


class PickColourOnlyItsProperty(unittest.TestCase):
    def test_apply_sets_only_the_property_the_field_is_for(self):
        try:
            root = tk.Tk()
        except tk.TclError:
            self.skipTest("no display")
        root.withdraw()
        self.addCleanup(root.destroy)
        ed = _editor(None)
        calls = []
        ed.on_prop_change = lambda prop, value: calls.append((prop, value))
        var = tk.StringVar(master=root, value="#111111")
        # the field's trace, as update_properties_panel wires it: var.set fires it with the field's own property
        var.trace_add("write", lambda *_: ed.on_prop_change("background", var.get()))
        ed.palette = mock.Mock(get=lambda _name: None)
        captured = {}

        def form_entry(parent, text_var, font):
            captured["chosen"] = text_var
            text_var.set("#ABCDEF")

        buttons = {}

        def make_button(parent, text, command, *a, **k):
            buttons[text] = command
            return mock.Mock(pack=lambda *_a, **_k: None)

        modal = mock.Mock(body=tk.Frame(root))
        with mock.patch.object(te, "Modal", return_value=modal), \
                mock.patch.object(te, "form_entry", form_entry), \
                mock.patch.object(te, "form_label", lambda *a, **k: None), \
                mock.patch.object(te, "make_button", make_button):
            ed.pick_color(var)
        buttons[te.tr("Use colour")]()
        self.assertEqual(calls, [("background", "#ABCDEF")])


class DuplicateStaysOnScreen(unittest.TestCase):
    def test_copy_is_moved_back_inside_its_painted_extent(self):
        ed = _editor(None)
        src = te.WidgetConfig(id="text_1", type="text", x=460, y=10, w=10, h=10)
        ed.widgets, ed.selected_widget = [src], src
        ed.get_canvas_size = lambda: (480, 320)
        ed._shot = lambda: None
        ed.widget_box = lambda w, shot: (w.x, w.y, w.x + 100, w.y + 20)  # paints 100 px, wider than w
        ed.duplicate_selected_widget()
        copy = ed.widgets[-1]
        self.assertIsNot(copy, src)
        self.assertLessEqual(copy.x + 100, 480)
        self.assertEqual(copy.x, 380)


if __name__ == "__main__":
    unittest.main(verbosity=2)
