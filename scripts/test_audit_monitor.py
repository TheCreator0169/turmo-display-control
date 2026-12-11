#!/usr/bin/env python3
"""Tests for the Monitor audit: one settings.json read per tick, serial stats written at most every 2 s, and the
dimming / colour tables cached while their output stays byte-identical to the old per-frame formula.

Run:  .venv-win\\Scripts\\python.exe scripts\\test_audit_monitor.py
"""
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from PIL import Image  # noqa: E402

import settings as st  # noqa: E402


def old_dim_image(image, percent):
    """The dimming formula as it was before the table cache (per-frame list)."""
    percent = int(percent)
    if percent >= 100:
        return image
    factor = max(percent, 0) / 100
    return image.point([int(i * factor + 0.5) for i in range(256)] * len(image.getbands()))


def old_correct_panel(image, gain=None):
    """The colour-curve formula as it was before the table cache (per-frame tables)."""
    tables = st.panel_luts()
    gains = st.gain_values(gain or {})
    if gains != (100, 100, 100):
        tables = [[min(255, round(v * g / 100)) for v in table] for table, g in zip(tables, gains)]
    r, g, b = tables
    return image.convert("RGB").point(r + g + b)


def sample_rgb():
    return Image.frombytes("RGB", (16, 16), bytes((i * 37 + i // 7) % 256 for i in range(16 * 16 * 3)))


class SettingsReadOnce(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = Path(self.tmp.name) / "settings.json"
        patch = mock.patch.object(st.Settings, "path", classmethod(lambda cls: self.path))
        patch.start()
        self.addCleanup(patch.stop)
        self.addCleanup(self.tmp.cleanup)

    def test_one_read_gives_the_settings_and_the_theme(self):
        self.path.write_text(json.dumps({"theme": "neon", "brightness": 40}), encoding="utf-8")
        real = Path.read_text
        reads = []

        def spy(path, *args, **kwargs):
            reads.append(path)
            return real(path, *args, **kwargs)

        with mock.patch.object(Path, "read_text", spy):
            settings, theme = st.Settings.load_once()
        self.assertEqual(len(reads), 1)
        self.assertEqual(theme, "neon")
        self.assertEqual(settings.brightness, 40)

    def test_load_still_returns_the_same_settings(self):
        self.path.write_text(json.dumps({"theme": "neon", "brightness": 40}), encoding="utf-8")
        self.assertEqual(st.Settings.load(), st.Settings.load_once()[0])

    def test_unreadable_file_gives_defaults_and_no_theme(self):
        self.assertEqual(st.Settings.load_once(), (st.Settings(), None))  # missing
        for text in ('{"theme": "ne', "[1, 2]"):  # half written, not an object
            self.path.write_text(text, encoding="utf-8")
            settings, theme = st.Settings.load_once()
            self.assertIsNone(theme, text)
            self.assertEqual(settings, st.Settings(), text)
        self.path.write_text('{"theme": 5}', encoding="utf-8")  # a non-name is no theme (load keeps its old behaviour)
        self.assertIsNone(st.Settings.load_once()[1])

    def test_monitor_loop_takes_the_theme_from_the_same_read(self):
        text = (ROOT / "scripts" / "turmo_runtime.py").read_text(encoding="utf-8")
        self.assertIn("live, setting_theme = Settings.load_once()", text)
        self.assertNotIn("_setting_theme(), landscape", text)


class SerialTimerThrottle(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.path = Path(self.tmp.name) / "serial_stats.json"

    def stored(self):
        return json.loads(self.path.read_text(encoding="utf-8"))

    def test_written_at_most_every_two_seconds(self):
        now = [100.0]
        timer = st.SerialTimer(self.path, clock=lambda: now[0])
        timer.record(0.01)  # first frame: written
        self.assertEqual(self.stored()["frames"], 1)
        for i in range(1, 20):  # 1.9 s of frames: not written
            now[0] = 100.0 + i * 0.1
            timer.record(0.02)
        self.assertEqual(self.stored()["frames"], 1)
        self.assertEqual(timer.frames, 20)  # the count still runs every frame
        now[0] = 102.0
        timer.record(0.02)
        self.assertEqual(self.stored(), {"ms": self.stored()["ms"], "frames": 21, "time": 102.0})

    def test_average_of_the_last_ten_frames_is_still_what_the_gui_reads(self):
        now = [0.0]
        timer = st.SerialTimer(self.path, clock=lambda: now[0])
        for _ in range(5):
            timer.record(0.100)
            now[0] += 2.5
        for _ in range(10):
            timer.record(0.020)
            now[0] += 2.5
        ms, frames = st.read_serial_stats(self.path, now=now[0])
        self.assertAlmostEqual(ms, 20.0, places=3)
        self.assertEqual(frames, 15)


class ColourTablesCached(unittest.TestCase):
    def test_dim_image_matches_the_old_formula_byte_for_byte(self):
        for image in (sample_rgb(), sample_rgb().convert("L")):
            for percent in (0, 1, 33, 50, 80, 99, 100, 150, -5, 42.0):
                new = st.dim_image(image, percent).tobytes()
                self.assertEqual(new, old_dim_image(image, percent).tobytes(), (image.mode, percent))

    def test_correct_panel_matches_the_old_formula_byte_for_byte(self):
        image = sample_rgb()
        for gain in (None, {}, {"r": 100, "g": 100, "b": 100}, {"r": 80, "g": 80, "b": 80},
                     {"r": 100, "g": 90, "b": 120}, {"r": "x", "g": 70, "b": 130}):
            new = st.correct_panel(image, True, gain).tobytes()
            self.assertEqual(new, old_correct_panel(image, gain).tobytes(), gain)

    def test_tables_are_built_once_and_reused(self):
        image = sample_rgb()
        st.correct_panel(image, True, {"r": 90, "g": 100, "b": 100})
        st.correct_panel(image, True, {"r": 90, "g": 100, "b": 100})
        self.assertGreaterEqual(st._panel_tables.cache_info().hits, 1)
        st.dim_image(image, 55)
        st.dim_image(image, 55)
        self.assertGreaterEqual(st._dim_table.cache_info().hits, 1)


class LoopPace(unittest.TestCase):
    def test_the_pause_leaves_out_the_time_already_spent(self):
        import turmo_runtime as rt
        with mock.patch.object(rt.time, "monotonic", return_value=100.3):
            self.assertAlmostEqual(rt.loop_pause(0.5, 100.0), 0.2)
            self.assertEqual(rt.loop_pause(0.5, 90.0), 0.05)

    def test_a_silent_cpu_helper_is_not_asked_again_for_five_seconds(self):
        import socket
        import turmo_runtime as rt
        with mock.patch.object(rt, "_HELPER_RETRY_AT", 0.0), mock.patch.object(rt, "_HELPER_LAST_LOG_TIME", 1e18),                 mock.patch.object(rt.time, "monotonic", return_value=100.0) as clock,                 mock.patch.object(socket, "create_connection", side_effect=TimeoutError("timed out")) as connect:
            for now in (100.0, 101.0, 104.9, 105.1):
                clock.return_value = now
                self.assertEqual(rt.read_cpu_temperature(), {})
            self.assertEqual(connect.call_count, 2)


class ElevatedHelperRuntime(unittest.TestCase):
    def test_the_user_environment_cannot_move_the_elevated_runtime(self):
        import os
        import cpu_temp_helper as helper
        bad = {"DOTNET_ROOT": "x", "CORECLR_ENABLE_PROFILING": "1", "PYTHONNET_PYDLL": "x.dll", "ProgramFiles": "x"}
        with mock.patch.dict(os.environ, bad):
            options = helper.trusted_dotnet()
            self.assertFalse([k for k in os.environ if k.upper().startswith(helper.DOTNET_ENV)])
        self.assertTrue(os.path.isfile(os.path.join(options["dotnet_root"], "dotnet.exe")))
        self.assertTrue(os.path.isfile(options["runtime_config"]))


class ChangedZonesOnly(unittest.TestCase):
    def setUp(self):
        import turmo_runtime as rt
        self.rt = rt
        self.disp = rt.TurmoDisplay("COM99", landscape=True)
        self.disp._serial = mock.Mock()
        self.disp._orientation = "landscape"
        self.base = Image.new("RGB", (480, 320))
        self.changed = self.base.copy()
        self.changed.paste((255, 255, 255), (100, 50, 120, 60))

    def writes(self, image, ok=True):
        self.disp._serial.write.reset_mock()
        self.assertEqual(self.disp.send_bitmap(image), ok)
        return [c.args[0] for c in self.disp._serial.write.call_args_list]

    def test_full_first_then_only_the_changed_box(self):
        full = self.rt.header(self.rt.CMD_DISPLAY_BITMAP, 0, 0, 479, 319)
        first = self.writes(self.base)
        self.assertEqual(first[0], full)
        self.assertEqual(sum(map(len, first[1:])), 480 * 320 * 2)
        self.assertEqual(self.writes(self.base), [])  # nothing changed: nothing sent
        part = self.writes(self.changed)
        self.assertEqual(part[0], self.rt.header(self.rt.CMD_DISPLAY_BITMAP, 100, 50, 119, 59))
        self.assertEqual(b"".join(part[1:]), bytes([255]) * (20 * 10 * 2))

    def test_a_one_level_colour_change_is_sent(self):
        before = Image.new("RGB", (480, 320), (100, 100, 103))
        after = before.copy()
        after.putpixel((7, 9), (100, 100, 104))  # one blue level, a different RGB565 value
        self.writes(before)
        self.assertEqual(self.writes(after)[0], self.rt.header(self.rt.CMD_DISPLAY_BITMAP, 7, 9, 7, 9))

    def test_the_screen_is_repainted_in_small_bands_within_a_minute(self):
        self.writes(self.base)
        rows = set()
        for _ in range(self.rt.REPAIR_BANDS):
            self.assertEqual(self.writes(self.base), [])  # not due yet
            self.disp._band_at -= self.rt.REPAIR_SECONDS / self.rt.REPAIR_BANDS
            sent = self.writes(self.base)
            pixels = sum(map(len, sent[1:]))
            self.assertEqual(pixels, 480 * 320 * 2 // self.rt.REPAIR_BANDS)  # one band, never the whole frame
            rows.add(sent[0])
        expected = {self.rt.header(self.rt.CMD_DISPLAY_BITMAP, 0, 20 * i, 479, 20 * i + 19) for i in range(16)}
        self.assertEqual(rows, expected)  # together they cover every row

    def test_whole_frame_again_after_a_failure_or_a_turn(self):
        full = self.rt.header(self.rt.CMD_DISPLAY_BITMAP, 0, 0, 479, 319)
        self.writes(self.base)
        self.disp._serial.write.side_effect = self.rt.serial.SerialException("pulled")
        with self.assertRaises(self.rt.serial.SerialException):
            self.disp.send_bitmap(self.changed)  # the header write raises; UsbLink catches it
        self.disp._serial.write.side_effect = None
        self.assertEqual(self.writes(self.changed)[0], full)
        self.disp.set_landscape(False)
        turned = self.writes(Image.new("RGB", (320, 480)))
        self.assertIn(self.rt.header(self.rt.CMD_DISPLAY_BITMAP, 0, 0, 319, 479), turned)


if __name__ == "__main__":
    unittest.main(verbosity=2)
