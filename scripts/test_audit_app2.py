#!/usr/bin/env python3
"""Idle-work tests for turmo_app_enhanced.py: hidden pages are not drawn, slider drags save once (Tk is stubbed).

Run:  .venv-win\\Scripts\\python.exe scripts\\test_audit_app2.py
"""
import os
import sys
import threading
import unittest
from collections import deque
from types import SimpleNamespace
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, ROOT)

import turmo_app_enhanced as app  # noqa: E402
from scripts import gui_design as gd  # noqa: E402


class Var:
    def __init__(self, value=""):
        self.value = value

    def get(self):
        return self.value

    def set(self, value):
        self.value = value


class Label:
    def __init__(self):
        self.opts = {}
        self.configs = 0

    def config(self, **kw):
        self.configs += 1
        self.opts.update(kw)

    def cget(self, key):
        return self.opts.get(key, "")


class FakeRoot:
    """Records after/after_cancel so a test can fire the timer itself."""

    def __init__(self):
        self.jobs = {}
        self.cancelled = []
        self.counter = 0
        self.closed = []

    def after(self, ms, cb=None):
        self.counter += 1
        self.jobs[self.counter] = (ms, cb)
        return self.counter

    def after_cancel(self, job):
        self.cancelled.append(job)
        self.jobs.pop(job, None)

    def state(self):
        return "normal"

    def quit(self):
        self.closed.append("quit")

    def destroy(self):
        self.closed.append("destroy")

    def withdraw(self):
        self.closed.append("withdraw")


def make_view(page="Dashboard"):
    """A TurmoApp without Tk: the Dashboard and Sensors widgets are Label stubs."""
    obj = app.TurmoApp.__new__(app.TurmoApp)
    obj.root = FakeRoot()
    obj._startup_log = None
    obj._preview_lock = threading.Lock()
    obj._preview_readings = {}
    obj.preview_running = False
    obj.settings = SimpleNamespace(orientation="landscape", units={"temp": "celsius"}, theme="cyberpunk-neon")
    obj.nb = mock.Mock()
    obj.nb.index.return_value = gd.SIDEBAR_ITEMS.index(page)
    obj._lazy_pages = {}
    obj._sidebar_items = []
    obj._dash_hist = {k: deque(maxlen=60) for k in ("cpu.load", "cpu.temp")}
    spot = SimpleNamespace(winfo_width=lambda: 100, winfo_height=lambda: 40)
    obj.dash_values = {}
    obj.dash_metrics = {"cpu.load": (Label(), spot, "#22D3EE", "{value:.0f}%", "cpu.load", 100),
                        "cpu.temp": (Label(), spot, "#F59E0B", "{value:.0f}°C", "cpu.temp", 100)}
    obj._sensor_rows = {"cpu.load": (Label(), Label())}
    obj._sensor_hist = {"cpu.load": deque(maxlen=60)}
    obj._psutil_readings = mock.Mock(return_value={"cpu.load": 17.2, "cpu.temp": 55.0})
    return obj


class HiddenPagesAreNotDrawn(unittest.TestCase):
    def test_dashboard_history_grows_but_nothing_is_drawn_while_hidden(self):
        obj = make_view("Monitor")
        with mock.patch.object(app, "draw_spark") as spark:
            obj._refresh_dashboard_metrics(draw=False)
            obj._refresh_dashboard_metrics(draw=False)
        spark.assert_not_called()
        self.assertEqual([l.configs for l, *_ in obj.dash_metrics.values()], [0, 0])
        self.assertEqual(list(obj._dash_hist["cpu.load"]), [17.2, 17.2])

    def test_sensor_history_grows_but_nothing_is_drawn_while_hidden(self):
        obj = make_view("Monitor")
        with mock.patch.object(app, "draw_spark") as spark:
            obj._refresh_sensor_panel(draw=False)
        spark.assert_not_called()
        self.assertEqual(obj._sensor_rows["cpu.load"][1].configs, 0)
        self.assertEqual(list(obj._sensor_hist["cpu.load"]), [17.2])

    def test_tick_draws_the_dashboard_only_while_it_is_on_screen(self):
        obj = make_view("Monitor")
        obj._watch_port = mock.Mock()
        obj._update_poll_on = mock.Mock()
        obj._refresh_preview_info = mock.Mock()
        obj._refresh_dashboard_status = mock.Mock()
        obj._refresh_dashboard_preview = mock.Mock()
        obj._refresh_dashboard_metrics = mock.Mock()
        obj._refresh_sensor_panel = mock.Mock()
        obj._refresh_dashboard()
        obj._refresh_dashboard_status.assert_not_called()
        obj._refresh_dashboard_preview.assert_not_called()
        obj._refresh_dashboard_metrics.assert_called_once_with(draw=False)
        obj._refresh_sensor_panel.assert_called_once_with(draw=False)
        self.assertEqual(obj.root.jobs[max(obj.root.jobs)][0], 1000)  # the loop goes on

        obj.nb.index.return_value = gd.SIDEBAR_ITEMS.index("Dashboard")
        obj._refresh_dashboard()
        obj._refresh_dashboard_status.assert_called_once()
        obj._refresh_dashboard_preview.assert_called_once()
        obj._refresh_dashboard_metrics.assert_called_with(draw=True)

    def test_showing_the_dashboard_draws_it_once_at_once(self):
        obj = make_view("Monitor")
        obj._refresh_dashboard_metrics(draw=False)  # a tick while hidden
        obj._refresh_dashboard_status = mock.Mock()
        obj._refresh_dashboard_preview = mock.Mock()
        obj.nb.index.return_value = gd.SIDEBAR_ITEMS.index("Dashboard")
        with mock.patch.object(app, "draw_spark") as spark:
            obj._sync_sidebar()
        obj._refresh_dashboard_status.assert_called_once()
        obj._refresh_dashboard_preview.assert_called_once()
        self.assertEqual(spark.call_count, len(obj.dash_metrics))
        self.assertEqual(obj.dash_metrics["cpu.load"][0].opts["text"], "17%")

    def test_showing_the_sensors_page_draws_its_rows_once(self):
        obj = make_view("Monitor")
        obj._refresh_sensor_panel(draw=False)
        obj._chart_name, obj._chart_value, obj._chart = Var("CPU load"), Label(), SimpleNamespace(
            winfo_width=lambda: 100, winfo_height=lambda: 40)
        obj.nb.index.return_value = gd.SIDEBAR_ITEMS.index("Sensors & Graphs")
        with mock.patch.object(app, "draw_spark") as spark:
            obj._sync_sidebar()
        spark.assert_called_once()
        self.assertEqual(obj._sensor_rows["cpu.load"][1].opts["text"], "17%")

    def test_the_unit_is_read_once_per_draw(self):
        obj = make_view("Dashboard")
        obj.temp_unit = mock.Mock(return_value="celsius")
        with mock.patch.object(app, "draw_spark"):
            obj._refresh_dashboard_metrics()
        self.assertEqual(obj.temp_unit.call_count, 1)


class SliderSaves(unittest.TestCase):
    def make(self):
        obj = make_view("Settings")
        obj.settings = SimpleNamespace(brightness=100, font_scale=1.0, color_gain={"r": 100, "g": 100, "b": 100},
                                       save=mock.Mock())
        return obj

    def fire_timer(self, obj):
        for job, (_ms, cb) in list(obj.root.jobs.items()):
            obj.root.jobs.pop(job)
            cb()

    def test_a_drag_of_many_steps_is_one_save_after_the_delay(self):
        obj = self.make()
        for value in range(60, 66):
            obj.on_brightness_change(value)
        self.assertEqual(obj.settings.brightness, 65)  # the attribute is set at once
        obj.settings.save.assert_not_called()
        self.assertEqual(len(obj.root.jobs), 1)
        ms, _cb = next(iter(obj.root.jobs.values()))
        self.assertTrue(150 <= ms <= 250, ms)
        self.assertEqual(len(obj.root.cancelled), 5)  # each step replaced the pending save
        self.fire_timer(obj)
        obj.settings.save.assert_called_once()

    def test_font_scale_and_colour_gain_are_debounced_too(self):
        obj = self.make()
        for value in (1.1, 1.2, 1.3):
            obj.on_font_scale_change(value)
        obj.on_color_gain_change("g", 80.0)
        obj.on_color_gain_change("g", 85.0)
        self.assertEqual(obj.settings.font_scale, 1.3)
        self.assertEqual(obj.settings.color_gain["g"], 85)
        obj.settings.save.assert_not_called()
        self.fire_timer(obj)
        obj.settings.save.assert_called_once()

    def test_flush_saves_a_waiting_change_at_once_and_only_once(self):
        obj = self.make()
        obj.on_brightness_change(42)
        obj._flush_settings()
        obj.settings.save.assert_called_once()
        self.assertEqual(obj.root.jobs, {})  # the timer is gone: nothing saves twice
        obj._flush_settings()
        obj.settings.save.assert_called_once()

    def test_a_locked_settings_file_does_not_stop_the_flush_from_returning(self):
        obj = self.make()
        obj.on_brightness_change(42)
        obj.settings.save.side_effect = PermissionError("locked")
        obj._flush_settings()  # quit and close call this: it must not raise
        obj.settings.save.assert_called_once()

    def test_quit_flushes_a_waiting_change(self):
        obj = self.make()
        obj.on_brightness_change(42)
        obj.stop_monitor = mock.Mock()
        obj.tray_icon = None
        obj._mutex = None
        with mock.patch.object(app, "_log_event"):
            obj.quit_app()
        obj.settings.save.assert_called_once()
        self.assertEqual(obj.root.closed, ["quit", "destroy"])

    def test_hiding_to_the_tray_flushes_a_waiting_change(self):
        obj = self.make()
        obj.on_font_scale_change(1.25)
        with mock.patch.object(app, "_log_event"):
            obj.on_close()
        obj.settings.save.assert_called_once()
        self.assertEqual(obj.root.closed, ["withdraw"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
