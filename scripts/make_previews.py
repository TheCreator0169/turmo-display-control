#!/usr/bin/env python3
"""Redraw the official theme pictures in previews/ from the current theme.json files (v0.2.9).

The same renderer and demo readings as the GUI's Live Preview. The Gallery shows these pictures, and
`TURMO-Monitor --once` sends them to the LCD.

Run:  .venv-win\\Scripts\\python.exe scripts\\make_previews.py
"""
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "vendor"))
sys.path.insert(0, str(ROOT / "scripts"))
os.chdir(ROOT)

from libre_panel.render.renderer import Renderer  # noqa: E402
from libre_panel.sensors.base import Reading  # noqa: E402
from libre_panel.sensors.demo import demo_snapshot  # noqa: E402
from libre_panel.theme.model import load_theme  # noqa: E402

NAMES = ["clean-white", "cyberpunk-neon", "futuristic-hud", "hardware-dashboard", "matrix-terminal",
         "minimal-dark", "rgb-gaming", "custom-blank-canvas",
         "storm-core", "silicon-lab", "core-matrix", "redline",
         "pixel-pet", "daily-silicon", "core-city", "flight-deck", "deep-sonar", "scope-3000", "liquid-loop",
         "blueprint", "departures", "sunset-drive", "the-hive", "swiss-poster", "amber-hifi",
         "quiet-station", "zen-garden", "hairline", "bauhaus", "e-paper", "quiet-sky",
         "dot-grid", "silicon-metro", "liftoff", "receipt", "mixtape", "fish-tank",
         "elements", "chalkboard",
         "boot-log", "task-bars", "amber-console", "punch-card", "blue-files", "teletext",
         "neon-sign", "plasma-rings", "light-tubes", "visor", "mech", "orbit",
         "herbarium", "server-rack", "hero-sheet", "block-stack", "boss-fight", "versus"]
SIZES = {"": (480, 320), "-320x480": (320, 480)}  # landscape, portrait


def snapshot(name):
    """Demo readings; Core Matrix and the VRAM themes also get 16 threads and a VRAM value, which the demo lacks."""
    snap = demo_snapshot()
    snap.readings["gpu.vram_used"] = Reading("gpu.vram_used", 5.2, "GB", "VRAM used")
    snap.readings["gpu.vram_load"] = Reading("gpu.vram_load", 43.0, "%", "VRAM load")
    for n in range(9, 17):
        load = snap.readings[f"cpu.core.{n - 8}.load"].value * 0.7
        snap.readings[f"cpu.core.{n}.load"] = Reading(f"cpu.core.{n}.load", load, "%", f"Core {n}")
    return snap


def main():
    for name in NAMES:
        for suffix, size in SIZES.items():
            theme = load_theme((ROOT / "themes" / f"{name}{suffix}").resolve())
            renderer = Renderer(theme, preview=True)
            frame, _ = renderer.render(snapshot(name))
            renderer.close()
            assert frame.size == size, (name, suffix, frame.size)
            frame.save(ROOT / "previews" / f"{name}{suffix}.png")
            print(f"{name}{suffix}.png {frame.size}")


if __name__ == "__main__":
    main()
