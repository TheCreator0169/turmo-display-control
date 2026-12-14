<p align="center"><img src="assets/turmo_icon.png" alt="TURMO logo" width="140"></p>

# TURMO Display Control — Windows Application

A professional Windows application for controlling TURMO 3.5" USB displays (VID:PID 1A86:5722).

<p align="center"><img src="assets/readme/dashboard.png" alt="TURMO Dashboard" width="800"></p>

[![Buy Me A Coffee](https://img.buymeacoffee.com/button-api/?text=Buy%20me%20a%20coffee&emoji=&slug=TheCreator0169&button_colour=FFDD00&font_colour=000000&font_family=Cookie&outline_colour=000000&coffee_colour=ffffff)](https://www.buymeacoffee.com/TheCreator0169)

## Features

- **Native Rust app** (egui): one small program, no runtime to install; Dashboard, live screen preview, light or dark window, and a small Minimalist window
- **Languages**: English, Français, Português
- **Theme Gallery** with all built-in themes (Cyberpunk Neon, Matrix Terminal, Minimal Dark, etc.)
- **Visual Drag-and-Drop Theme Editor** — create custom layouts visually
- **Portrait & Landscape** orientation selector
- **Real-time Sensor Monitoring**: CPU/GPU/RAM/Network/Disk
- **CPU Temperature** via LibreHardwareMonitor + [PawnIO](https://pawnio.eu) driver
- **NVIDIA GPU Monitoring** via NVML (multi-GPU support)
- **Graph Customization** — select sensors, ranges, colors, history length
- **Brightness & Refresh Rate** controls
- **System Tray Integration** — a click opens a quick panel (status, CPU/GPU/RAM, Start/Stop, brightness), a double click opens the window
- **Windows Startup** — optional auto-start on login
- **Automatic USB Detection & Reconnection**
- **Local Settings Persistence** (JSON config)
- **One-Click Windows Installer**
- **No Cloud Dependency** — fully local operation; the only network call is the **Update** button in About, which asks GitHub for the latest release when you press it

## Before you download

For the **CPU temperature**, install this first (everything else works without it):

| What | Link | Needed? |
|---|---|---|
| **PawnIO** driver (v2.2.0 or newer) | <https://pawnio.eu> | Yes, for the CPU temperature. Not installed by TURMO. |
| **LibreHardwareMonitor** | <https://github.com/LibreHardwareMonitor/LibreHardwareMonitor> | No: its library is already inside TURMO. Link given for reference. |

Without PawnIO the app still runs; only the CPU temperature is missing.

## Quick Start

### Windows Installation (setup)
1. Run `TURMO-Setup-<version>.exe` and accept the administrator prompt
2. Choose the options: desktop shortcut, start with Windows (both off by default)
3. Launch from Start Menu → **TURMO Display Control**

The setup also registers the elevated task that reads the CPU temperature, so the app never asks for it again.
The setup is not code-signed: Windows SmartScreen may warn. Installing over an older version keeps your settings and
custom themes. Uninstalling asks whether to delete them (the default is to keep them).

## Requirements

- Windows 10/11 (64-bit)
- TURMO 3.5" USB display connected (CH340 serial, VID:PID 1A86:5722)
- [PawnIO driver v2.2.0+](https://pawnio.eu) (for CPU temperature)
- [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor): bundled, nothing to install
- NVIDIA GPU (optional, for GPU monitoring)

## Hardware Setup

1. Install the [PawnIO driver](https://pawnio.eu) (needed for the CPU temperature):
   - Download the setup from <https://pawnio.eu>
   - Run it and approve the UAC prompt

2. Connect the TURMO display via USB
   - It appears as a COM port (CH340)
   - Auto-detected by the application

## Usage

### Main Pages

**Dashboard** — device status, Start / Stop / Restart / Test image, live view of the display, quick theme
**Monitor** — start/stop the display monitor, view logs
**Live Preview** — real-time preview of the display output with sensor values
**Gallery** — all themes, Landscape or Portrait previews
**Theme Editor** — visual drag-and-drop theme editor
**Sensors & Graphs** — choose graph sensors, ranges, colors
**Settings** — sensors, units, widgets, startup, brightness, App theme (Default, Minimalist); the Theme switch in the sidebar toggles dark and light
**Diagnostics** and **About** — checks, version info

### Theme Editor

1. Select **Theme Editor** tab
2. Choose widgets from the palette on the left
3. Drag widgets on the canvas to position them
4. Click a widget to edit its properties (sensor, color, size, etc.)
5. Use **Save Theme** to write changes to the theme file
6. **Export/Import JSON** for sharing themes

### System Tray

- Click the tray icon → quick panel above the taskbar (setting `quick_panel`, on by default; off: opens the window)
- Double click → show the window
- Right-click → Open TURMO, Start/Stop Monitor, Quit
- Monitor continues running when the window is hidden

### Windows Startup

- Enable in **Settings** tab → "Start TURMO monitor on Windows login"
- Runs monitor automatically at login (headless, no GUI)

## Configuration

- Settings: `%APPDATA%\TURMO\settings.json`
- Logs: `%LOCALAPPDATA%\TURMO\logs` (old logs are removed by themselves: Settings > Logs sets how many days and how many MB to keep)
- Custom themes: `%APPDATA%\TURMO\themes\custom`
- USB: if the display is unplugged, off or asleep, the Monitor keeps trying by itself (0.5, 1, 2, then 5 s) and the app shows
  Connecting, Reconnecting or Not found; it never needs a restart
- Themes: `themes\<name>\theme.json` (landscape) and `<name>-320x480` (portrait)

## Building from Source

TURMO is a Rust workspace of three crates (`turmo-gui`, `turmo-monitor`, `turmo-helper`) plus the installer script.
Install Rust (stable) and, for the setup, [Inno Setup 6](https://jrsoftware.org/isinfo.php). From the project root, in PowerShell:

```
# Build the three programs (the remap flags keep your user name out of the exes)
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE\.cargo=/cargo --remap-path-prefix=$env:USERPROFILE\.rustup=/rustup --remap-path-prefix=$env:USERPROFILE=/home"
cargo build --release --manifest-path turmo-gui\Cargo.toml
cargo build --release --manifest-path turmo-monitor\Cargo.toml
cargo build --release --manifest-path turmo-helper\Cargo.toml

# Tests of the GUI
cargo test --release --manifest-path turmo-gui\Cargo.toml

# The setup (after editing the version in installer\turmo.iss)
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /DAppVersion=vX.Y.Z.W installer\turmo.iss
```

Current version: `VERSION` in `turmo-gui\src\main.rs` (four parts, for example 0.4.1.1; `Cargo.toml` keeps the first three).
The Python version (v0.3.9.15 and older) is in the git history, tag `v0.3.9.15`.

## License

TURMO is free software under the **GNU General Public License, version 3 or later** (GPL-3.0-or-later), see `LICENSE`.
Copyright (c) 2026 TheCreator0169. It bundles `libre_panel` (GPL-3.0-or-later), LibreHardwareMonitor (MPL-2.0) and other parts: see `THIRD_PARTY_NOTICES.md`.
Whoever receives a TURMO build may ask for its source code; it is this repository, at the tag of the version.

## Credits

- TURMO-OpenSource community
- libre-panel library
- [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor)
- [PawnIO](https://pawnio.eu) driver by namazso