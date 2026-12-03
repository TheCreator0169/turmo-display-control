#!/usr/bin/env python3
"""Page audit tests: graph theme encoding, Minimalist theme tiles, log and thumbnail refresh (Tk stubbed: no window).

Run:  .venv-win\\Scripts\\python.exe scripts\\test_audit_pages.py
"""
import builtins
import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, ROOT)

from scripts import diagnostics_page, gallery_page, graph_page, minimal_ui, theme_paths  # noqa: E402

_REAL_OPEN = builtins.open


def _cp1252_open(file, mode="r", *args, **kwargs):
    """The open() of a PC whose default text encoding is cp1252 (text modes without an encoding)."""
    if "b" not in mode and "encoding" not in kwargs:
        kwargs["encoding"] = "cp1252"
    return _REAL_OPEN(file, mode, *args, **kwargs)


class Var:
    def __init__(self, value=""):
        self.value = value

    def get(self):
        return self.value

    def set(self, value):
        self.value = value


class Recorder:
    """A stand-in for a tk Text or Label: records config and text calls."""

    def __init__(self):
        self.deletes = 0
        self.inserts = []

    def config(self, **kw):
        pass

    def cget(self, key):
        return "normal"

    def yview(self):
        return (0.0, 1.0)

    def see(self, _index):
        pass

    def delete(self, *_args):
        self.deletes += 1

    def insert(self, _index, text, *_tags):
        self.inserts.append(text)


class GraphEncodingTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.theme_dir = self.tmp / "mine"
        self.theme_dir.mkdir()
        self.theme_file = self.theme_dir / "theme.json"
        doc = {"name": "Mine", "widgets": [
            {"type": "text", "id": "t1", "format": "{:.0f}°C"},
            {"type": "graph", "id": "Temp °", "sensor": "cpu.temp", "min": 0, "max": 100, "color": "@accent",
             "fill": True, "history": 120, "smooth": True}]}
        # the official themes store the degree sign as UTF-8 bytes
        self.theme_file.write_bytes(json.dumps(doc, ensure_ascii=False).encode("utf-8"))

    def _page(self):
        page = SimpleNamespace(settings=SimpleNamespace(theme="mine"), graph_configs=[],
                               refresh_graph_tree=mock.Mock(), show_info=mock.Mock(), show_error=mock.Mock(),
                               editor_initialized=False, theme_editor=None)
        return page

    def test_load_reads_utf8_under_cp1252_default(self):
        page = self._page()
        with mock.patch.dict(graph_page.__dict__, {"open": _cp1252_open}), \
                mock.patch.object(theme_paths, "folder", return_value=self.theme_dir):
            graph_page.GraphPage.load_graphs_from_theme(page)
        self.assertEqual(page.graph_configs[0]["id"], "Temp °")

    def test_save_keeps_degree_sign_under_cp1252_default(self):
        page = self._page()
        page.graph_configs = [{"id": "g1", "sensor": "cpu.load", "min": 0, "max": 100, "color": "@accent",
                               "fill": True, "history": 120, "smooth": True}]
        with mock.patch.dict(graph_page.__dict__, {"open": _cp1252_open, "is_editable_theme": lambda s: True}), \
                mock.patch.object(theme_paths, "own_copy", return_value=self.theme_dir):
            graph_page.GraphPage.save_graphs_to_theme(page)
        saved = json.loads(self.theme_file.read_bytes().decode("utf-8"))
        self.assertEqual(saved["widgets"][0]["format"], "{:.0f}°C")
        self.assertNotIn("Â", self.theme_file.read_bytes().decode("utf-8"))


class MinimalTileTests(unittest.TestCase):
    class FakeApp:
        def __init__(self, themes):
            self.themes = themes
            self.theme_var = Var("a")
            self.ui_semibold = ("x", 10)
            self.on_theme_change = mock.Mock()

        def get_available_themes(self):
            return list(self.themes)

        def theme_swatches(self, slug):
            return []

    class FakeTile:
        def __init__(self, slug):
            self.slug = slug

        def pack(self, **_kw):
            pass

    class FakeView:
        refresh_themes = minimal_ui.MinimalView.refresh_themes
        _build_theme_tiles = minimal_ui.MinimalView._build_theme_tiles
        _pick_theme = minimal_ui.MinimalView._pick_theme

        def __init__(self, themes):
            self.app = MinimalTileTests.FakeApp(themes)
            self._theme_host = SimpleNamespace(winfo_children=lambda: [])
            self.theme_tiles = {}
            self._tile_names = []

    def setUp(self):
        patcher = mock.patch.object(minimal_ui, "ChoiceTile",
                                    side_effect=lambda parent, slug, *a, **k: self.FakeTile(slug))
        self.tile_cls = patcher.start()
        self.addCleanup(patcher.stop)
        self.view = self.FakeView(["a", "b"])
        self.view._build_theme_tiles()

    def test_created_theme_appears_after_refresh(self):
        self.view.app.themes.append("c")
        self.view.refresh_themes()
        self.assertIn("c", self.view.theme_tiles)

    def test_unchanged_list_is_not_rebuilt(self):
        builds = self.tile_cls.call_count
        self.view.refresh_themes()
        self.assertEqual(self.tile_cls.call_count, builds)

    def test_deleted_theme_disappears_and_its_tile_cannot_apply(self):
        self.view.app.themes.remove("b")
        self.view.refresh_themes()
        self.assertNotIn("b", self.view.theme_tiles)
        self.view._pick_theme("b")  # a tile drawn before the delete: the slug is gone, nothing is applied
        self.view.app.on_theme_change.assert_not_called()
        self.assertEqual(self.view.app.theme_var.get(), "a")

    def test_pick_existing_theme_applies_it(self):
        self.view._pick_theme("b")
        self.assertEqual(self.view.app.theme_var.get(), "b")
        self.view.app.on_theme_change.assert_called_once()


class DiagnosticsLogTests(unittest.TestCase):
    class FakeDiag(diagnostics_page.DiagnosticsPage):
        def __init__(self):
            self.diag_log = Recorder()
            self._diag_clear_pos = 0

        def _refresh_diag_errors(self, errors):
            pass

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.log = self.tmp / "runtime.log"
        self.log.write_text("[2026-12-03T10:00:00.000] [INFO]  first\n", encoding="utf-8")
        for name, value in (("get_runtime_log_path", lambda: self.log), ("RUNTIME_LOGGING_AVAILABLE", True)):
            patcher = mock.patch.object(diagnostics_page, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        self.page = self.FakeDiag()

    def test_unchanged_log_is_not_rebuilt(self):
        self.page._refresh_diag_log()
        self.assertEqual(self.page.diag_log.deletes, 1)
        self.page._refresh_diag_log()
        self.assertEqual(self.page.diag_log.deletes, 1)

    def test_grown_log_is_rebuilt(self):
        self.page._refresh_diag_log()
        with _REAL_OPEN(self.log, "a", encoding="utf-8") as f:
            f.write("[2026-12-03T10:00:01.000] [INFO]  second\n")
        self.page._refresh_diag_log()
        self.assertEqual(self.page.diag_log.deletes, 2)

    def test_clear_still_empties_the_view(self):
        self.page._refresh_diag_log()
        before = self.page.diag_log.deletes
        self.page._diag_clear_pos = os.path.getsize(self.log)  # what Clear sets, then it refreshes
        self.page._refresh_diag_log()  # same file size, new clear point: rebuilt (empty view)
        self.assertEqual(self.page.diag_log.deletes, before + 1)

    def test_log_stamp_none_when_no_log(self):
        with mock.patch.object(diagnostics_page, "get_runtime_log_path", lambda: self.tmp / "missing.log"):
            self.assertIsNone(self.page._log_stamp())


class MinimalLogTests(unittest.TestCase):
    def test_log_rebuilt_only_when_stamp_changes(self):
        view = SimpleNamespace(_log_key=None, _log=Recorder())
        view.app = SimpleNamespace(_log_stamp=mock.Mock(return_value=("p", 1, 1, 0)),
                                   recent_log_entries=mock.Mock(return_value=[]))
        minimal_ui.MinimalView._refresh_log(view)
        minimal_ui.MinimalView._refresh_log(view)
        self.assertEqual(view.app.recent_log_entries.call_count, 1)
        view.app._log_stamp.return_value = ("p", 2, 2, 0)
        minimal_ui.MinimalView._refresh_log(view)
        self.assertEqual(view.app.recent_log_entries.call_count, 2)


class GalleryThumbnailTests(unittest.TestCase):
    class FakeGallery(gallery_page.GalleryPage):
        def __init__(self):
            self.settings = SimpleNamespace(orientation="landscape")
            self._gallery_images = []

    def setUp(self):
        from PIL import Image
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        (self.tmp / "previews").mkdir()
        self.png = self.tmp / "previews" / "official.png"
        Image.new("RGB", (400, 300), (10, 20, 30)).save(self.png)
        from PIL import ImageTk
        self.photo = mock.Mock(name="PhotoImage")
        self.enter(mock.patch.object(gallery_page, "DATA_ROOT", self.tmp))
        self.enter(mock.patch.object(theme_paths, "custom_dir", lambda: self.tmp / "custom"))
        self.enter(mock.patch.object(theme_paths, "is_custom", lambda name: False))
        self.enter(mock.patch.object(ImageTk, "PhotoImage", self.photo))
        counter = mock.patch("PIL.Image.open", wraps=Image.open)  # counts the PNG decodes
        self.open = counter.start()
        self.addCleanup(counter.stop)
        self.gallery = self.FakeGallery()

    def enter(self, patcher):
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_picture_decoded_once_until_file_changes(self):
        self.gallery._gallery_thumb("official", size=(190, 118))
        self.gallery._gallery_thumb("official", size=(190, 118))
        self.assertEqual(self.open.call_count, 1)
        self.assertEqual(self.photo.call_count, 2)  # a Tk image per draw, from the cached picture
        st = self.png.stat()
        os.utime(self.png, ns=(st.st_atime_ns, st.st_mtime_ns + 5_000_000_000))
        self.gallery._gallery_thumb("official", size=(190, 118))
        self.assertEqual(self.open.call_count, 2)

    def test_other_size_is_its_own_entry(self):
        self.gallery._gallery_thumb("official", size=(190, 118))
        self.gallery._gallery_thumb("official", size=(100, 60))
        self.assertEqual(self.open.call_count, 2)


class ShowInfoTests(unittest.TestCase):
    def test_show_info_is_a_toast(self):
        page = SimpleNamespace(toast=mock.Mock(), alert=mock.Mock())
        gallery_page.GalleryPage.show_info(page, "Title", "Text")
        page.toast.assert_called_once_with("Text")
        page.alert.assert_not_called()


if __name__ == "__main__":
    unittest.main(verbosity=2)
