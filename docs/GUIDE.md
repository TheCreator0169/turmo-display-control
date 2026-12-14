# TURMO Display Control: user guide

For the TURMO 3.5" USB display (VID:PID 1A86:5722) on Windows 10/11 (64-bit). Hardware details: `HARDWARE.md`.

## 1. Install

1. **Optional, for the CPU temperature only:** install the [PawnIO](https://pawnio.eu) driver (v2.2.0 or newer). TURMO does not install it. Without it everything works except the CPU temperature.
2. Run `TURMO-Setup-<version>.exe` and accept the administrator prompt. The setup is not code-signed, so Windows SmartScreen may warn.
3. Choose the options (desktop shortcut, start with Windows; both off by default).
4. Plug the display in. It appears as a COM port (CH340) and TURMO finds it by itself.

Installing over an older version keeps your settings and custom themes. Uninstalling asks whether to delete them (default: keep).

## 2. The window

The sidebar has three groups.

| Group | Page | What it does |
|---|---|---|
| Monitoring | **Dashboard** | Device status, Start / Stop / Restart / Test image, live view of the display, quick theme buttons, sensor tiles |
| | **Monitor** | The background worker that drives the display: start, stop, logs |
| | **Live Preview** | Draws the active theme with live readings, without touching the LCD |
| Design | **Gallery** | Pick a theme; Landscape or Portrait |
| | **Theme Editor** | Drag-and-drop editor for your own themes |
| | **Sensors & Graphs** | Live sensor values, the graphs your theme draws, units |
| System | **Settings** | Global configuration, the USB display, system preferences |
| | **Diagnostics** | USB link health, background workers, recent errors, recovery actions, live log |
| | **About** | Version info and the **Update** button |

The **Theme** switch at the bottom of the sidebar toggles the dark and the light window.

## 3. Use it

- **Start** on the Dashboard begins sending the active theme to the display. **Stop** frees the COM port. **Restart** resets the USB link. **Test image** shows an RGB test pattern.
- **Brightness** is in Settings (with the orientation, Landscape 480x320 or Portrait 320x480) and in the quick panel.
- **Themes:** Gallery lists the built-in themes (Cyberpunk Neon, Matrix Terminal, Minimal Dark and others) with a Landscape and a Portrait version of each. Click one to make it active.
- **Your own themes:** Theme Editor. Pick widgets from the palette on the left, drag them on the canvas, click a widget to edit its sensor, colour and size, then **Save Theme**. Export or import a theme as JSON to share it. Custom themes live in `%APPDATA%\TURMO\themes\custom`; built-in themes are never overwritten.
- **Language:** English, Français, Português (Settings > Language).

## 4. System tray

- Click the tray icon: a quick panel opens above the taskbar (status, CPU / GPU / RAM, Start / Stop, brightness). Setting `quick_panel` in `settings.json`; set it off and a click opens the window instead.
- Double click: show the window.
- Right click: Open TURMO, Start / Stop Monitor, Quit.
- The Monitor keeps running while the window is hidden.

## 5. Start with Windows

Settings > "Start with Windows" starts TURMO hidden in the tray at sign-in and starts the Monitor, so the display lights up by itself. "Show the TURMO logo while the window opens" turns the loading animation on or off.

## 6. Settings worth knowing

| Setting | Meaning |
|---|---|
| Colour correction | Evens out the screen's blue-heavy greys. Off sends the picture unchanged. "Reset colours" goes back to 100% for red, green, blue |
| COM port override | Empty means automatic detection |
| CPU temperature: Install or remove | Sets up the elevated scheduled task that reads the temperature (one Windows prompt). The setup already does this once |
| PawnIO driver | Shows whether the driver is installed; a button opens pawnio.eu |
| Write logs / Keep logs for / Size limit | Logs help when something goes wrong; old logs are removed by themselves |

## 7. Files

- Settings: `%APPDATA%\TURMO\settings.json`
- Logs: `%LOCALAPPDATA%\TURMO\logs` (`gui.log`)
- Custom themes: `%APPDATA%\TURMO\themes\custom`
- Built-in themes: `themes\<name>\theme.json` (landscape) and `<name>-320x480` (portrait), next to the program

## 8. Updates and privacy

TURMO works fully offline. The only network call is the **Update** button in About: when you press it, it asks GitHub for the latest release. Nothing is sent otherwise.

## 9. Troubleshooting

| Symptom | What to do |
|---|---|
| Dashboard says Connecting, Reconnecting or Not found | The display is unplugged, off or asleep. TURMO retries by itself (0.5, 1, 2, then 5 s); no restart needed. Check the cable, then Diagnostics |
| CPU temperature is missing | Install the PawnIO driver, then Settings > CPU temperature > Install |
| Windows SmartScreen warns on the setup | The setup is not code-signed. Compare its SHA-256 with `SHA256SUMS.txt` on the release page |
| Something else | Diagnostics > Recovery actions, then read `gui.log` |
