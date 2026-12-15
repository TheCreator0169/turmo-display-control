TURMO - CHANGELOG
=================

Builds, hashes and test results of every build are in BUILD_HISTORY.md.

v0.4.1.18 (2026-12-14)
---------------------
- Fix: the favorite heart is a plain heart (a line showed through the middle of the one drawn by hand); it now uses the Windows icon font.

v0.4.1.17 (2026-12-14)
---------------------
- New: favorite themes. A heart at the top right of every Gallery card (red outline; a click fills it, a second click removes it). The Dashboard "Quick theme" card shows your favorites only (6 at most; a seventh asks you to remove one first). With no favorite it says "No favorite theme" and links to the Gallery.
- Fix: the Windows notification shows the TURMO logo.
- Change: the rename button of your own themes moved left of the heart.

v0.4.1.16 (2026-12-14)
---------------------
- Fix: in Settings, the description text of a row (for example "Keep the logs") wraps and is no longer covered by the buttons beside it in a narrow window; when too little room is left, the buttons go under the text.

v0.4.1.15 (2026-12-14)
---------------------
- Fix: the Windows notification (display disconnected / connected again) is labelled "TURMO Display Control" instead of "turmo-gui.exe".

v0.4.1.14 (2026-12-14)
---------------------
- New: Settings > Startup, "Windows notification" switches the tray message on or off when the display is disconnected or connected again (on by default).
- Fix: Update, a second TURMO window can no longer delete the installer another window is downloading (only update folders older than an hour are cleaned).
- Fix: French and Portuguese for the two new Update error texts and the new switch.

v0.4.1.13 (2026-12-14)
---------------------
- Security: the installer only accepts a folder under Program Files (the CPU temperature helper runs with administrator rights, so its folder must not be writable by normal programs).
- Fix: Gallery, "Import theme" of a file with pictures into a new theme saves the theme first instead of failing.
- Fix: Update, a download failure says why (no connection, timeout, or GitHub refused the file) and old downloads in the temp folder are removed.
- Fix: Settings are saved one at a time, so two quick changes cannot overwrite each other.
- Fix: Theme Editor, pictures no longer used by a theme are deleted at save; two new themes on the same day get different names.
- Fix: the first-start window checks the COM ports in the background (no freeze every 3 seconds).
- Fix: the CPU temperature helper no longer waits a second for a silent connection; the helper task file escapes special characters in the user name and folder.

v0.4.1.12 (2026-12-14)
---------------------
- Fix: Theme Editor, "Picture box" and "Your picture" on a new or copied theme no longer save the theme when the file window is cancelled.
- Fix: Graph page, "Save to theme" keeps one width whether or not there are changes to save (it was wider in French when changes were waiting).

v0.4.1.11 (2026-12-14)
---------------------
- Changed: Graph page, Add graph, Remove, Load from theme and Save to theme now look like the °C / °F buttons (same height, fill and text).

v0.4.1.10 (2026-12-14)
---------------------
- Fix: Theme Editor, choosing a background on a new or copied theme did nothing. The theme is now saved first, then gets the picture.
  A refusal is written inside the Backgrounds window.
- Changed: Backgrounds window. The chosen background is outlined, names are centred, Close sits on the right. "Picture box" moved
  to the Theme Editor toolbar, next to Backgrounds.

v0.4.1.9 (2026-12-14)
---------------------
- New: Gallery, a pencil on your own themes renames them or moves them to another category.
- New: a message appears at the bottom right of the window (Copied, Exported, Imported...), then fades. It replaces the line of text
  that used to sit in the page.
- New: Windows notification when the display link is lost and when it is back (4 s of loss, so a blink stays silent).
- New: Settings > Display > Graphics card, when two or more NVIDIA cards are found.
- New: portable mode. A file named `portable` beside the exes keeps settings, themes and logs in a `data` folder there.
- New: plain-language messages for a busy port, a timeout, a full disk or a missing file (Test image, Monitor start, saving).
- New: uninstalling removes everything TURMO made: the app folder, `%LOCALAPPDATA%\TURMO`, the start-up entry and the helper task. Your
  settings and themes (`%APPDATA%\TURMO`) are deleted only if you answer Yes (a silent uninstall deletes them).
- Fixed: the "Import theme (.json)" label was not centred. Paths no longer show the user name (`%USERPROFILE%\...`); a click on a path
  copies it.

v0.4.1.8 (2026-12-14)
---------------------
- New: Welcome dialog at the very first start (language, display found, CPU temperature helper, Default or Minimalist look). It closes
  only with Done and never shows on an update.
- New: Settings > Backup & restore exports and imports all settings (`settings.json`); an import keeps the old file as `settings.json.bak`.
- New: the theme editor exports a theme as JSON (a zip when it uses pictures) and imports one, also from the Gallery ("Import theme (.json)").
- New: backgrounds in the editor (Midnight, Aurora, Grid, Carbon, Glow, Dots, or your own PNG), an Image widget and a Picture box. Pictures
  are PNG only and only for your own saved themes.

v0.4.1.7 (2026-12-14)
---------------------
- New: the Monitor measures disk speed (`disk.read`, `disk.write`, bytes per second, all fixed drives together). The "core-matrix"
  theme shows it; it showed "--" before.
- Sensors & Graphs lists every internal drive ("Disk C: %", "Disk D: %", ...), the letter comes from Windows. External USB disks
  are not counted (also not in the disk speed).

v0.4.1.6 (2026-12-14)
---------------------
- Fixed: the "task-bars" theme showed "Dsk [ ] --" on the display. It reads the sensor `disk.load` (v3 name), which the Rust Monitor
  did not provide. `disk.load` is now the system drive's load, same as `disk.1.load`.
- Sensors & Graphs: the disk sensor says which drive it reads ("Disk C: %"). Other pages and themes are unchanged.
- Known: the "core-matrix" theme reads `disk.read` / `disk.write` (disk speed), which the Monitor does not measure yet.

v0.4.1.5 (2026-12-14)
---------------------
- Installer: the "Start TURMO Display Control" box on the last page now starts the app as the normal user (`runasoriginaluser`),
  not elevated. Two freezes in `gui.log` (v4.0.7 on 2026-12-13, v0.4.1.4 on 2026-12-14) both happened on the first start launched
  by the installer, which was elevated; a start from the Start menu was fine.
- turmo-helper.exe now has the TURMO icon (it had none).
- gui.log: when the window freezes, the line now also says the last step the UI thread reached.

v0.4.1.4 (2026-12-14)
---------------------
- Installer: one name, "TURMO Display Control" (folder, Start menu, Windows entry, shortcuts). The word "v4" is gone. It uses the
  Windows entry of v3, so an install over v3 is an upgrade, and it removes the "TURMO Display Control v4" install of v0.4.1.1 to v0.4.1.3
  (settings and themes are kept).

v0.4.1.3 (2026-12-14)
---------------------
- New: start-up logo animation (as in v3, redone in Rust). A transparent 400x240 window shows the grey T, then the logo wipes in
  from left to right as the start-up progresses, then the main window opens. Not shown for the hidden start with Windows.
- Settings > Startup: "Loading animation" switch (on by default).

v0.4.1.2 (2026-12-14)
---------------------
- Fixed: the sidebar chip no longer flips between "TURMO" and "Waiting for the display" while the display works. Cause: two
  Monitors could run at once (the second lost the lock check and kept waiting for COM4) and both wrote the status file.
  The Monitor now re-checks its lock every tick and a duplicate leaves; the window ignores a stale status or one written by
  another Monitor.
- Settings > CPU temperature: "Enable CPU temperature" works (one Windows prompt) when the helper task is missing.
- Settings > Logs (as in v3): write logs on/off, keep for 1-30 days, size limit 10-100 MB, "Clean now", "Open folder".
  Old logs are removed at start and once a day.
- The window log (gui.log) records Monitor start / stop.

v0.4.1.1 (2026-12-14)
---------------------
- The project is now the Rust version (egui): GUI, Monitor and CPU temperature helper, all native, no Python.
  The Python version (v0.3.9.15 and older) stays in the git history, tag `v0.3.9.15`.
- Update button in About: it asks GitHub for the newest release when you press it, and offers the setup (its SHA-256
  is checked before it runs).
- Settings > Appearance: App theme (Default or Minimalist), UI font scale, Compact layout, Smooth page changes.
- Minimalist view: a small window (Home, Themes, Settings, More).
- Setting "Quick panel on tray click": off, a click on the tray icon opens the window.
- Same pages, themes (portrait and landscape), English / Français / Português and light / dark mode as the
  first Rust builds (numbered 4.0.x and 4.1.0 by mistake; the numbering is v0.4.x.y from now on).

v0.3.9.15 (2026-12-11)
----------------------
- The screen no longer freezes for a moment once a minute: it is refreshed a strip at a time.
- The window no longer freezes for seconds while the Gallery builds its cards (the first opening still takes about 1 s).
- Security: the CPU temperature helper, which runs as administrator, no longer takes its .NET settings from the user
  account; the update installer is downloaded into a new empty folder.
- Fix: a Monitor just stopped could show as running again for a moment.

v0.3.9.14 (2026-12-04)
----------------------
- One more game theme: Versus.

v0.3.9.13 (2026-12-04)
----------------------
- Seventeen new themes, in landscape and portrait: Boot Log, Task Bars, Amber Console, Punch Card, Blue Screen Files,
  Teletext, Neon Sign, Plasma Rings, Light Tubes, Visor, Mech, Orbit, Herbarium, Server Rack, Hero Sheet,
  Block Stack and Boss Fight.
- The LCD eases towards each new reading, so a spike no longer jumps on the screen.
- Fix: with many themes, opening the Gallery could hang or crash the app.

v0.3.9.12 (2026-12-04)
----------------------
- Fourteen new themes, in landscape and portrait: Quiet Station, Zen Garden, Hairline, Bauhaus, E-Paper, Quiet Sky,
  Dot Grid, Silicon Metro, Liftoff, Receipt, Mixtape, Fish Tank, Elements and Chalkboard.

v0.3.9.11 (2026-12-04)
----------------------
- The Gallery keeps its cards instead of building them again: the "All" tab comes back in a few hundredths of a second.

v0.3.9.10 (2026-12-04)
----------------------
- Thirteen new themes, in landscape and portrait: Pixel Pet, The Daily Silicon, Core City, Flight Deck, Deep Sonar,
  Scope 3000, Liquid Loop, Blueprint, Departures, Sunset Drive, The Hive, Swiss Poster and Amber Hi-Fi.
- New reading: video memory used, in percent.
- Fix: in Fahrenheit, bars and dials of a temperature now use a Fahrenheit scale.

v0.3.9.9 (2026-12-04)
----------------------
- Silicon Lab: RAM and VRAM swapped, so RAM is on the CPU side and VRAM on the GPU side.

v0.3.9.8 (2026-12-04)
----------------------
- Four new themes, in landscape and portrait: Storm Core, Silicon Lab, Core Matrix and Redline.
- Two new Gallery categories: Tech and Gaming.
v0.3.9.7 (2026-12-04)
----------------------
- The Monitor now follows the refresh setting: the time spent reading and sending is part of the interval, no longer added to it.
- Fix: when the CPU temperature helper does not answer, it is asked again after 5 seconds instead of holding every frame for 1 second.
v0.3.9.6 (2026-12-04)
----------------------
- Faster screen: only the parts of the picture that changed are sent; the whole picture is sent again once a minute. On the test screen one update went from 1.37 s to about 0.25 s (portrait) and 0.11 s (landscape).
- Fix: the Monitor started from source can load its theme again (the installed app was not affected).
v0.3.9.5 (2026-12-03)
----------------------
- Lighter code, same look: about 230 lines fewer (dead code, double redraws, unused texts and helpers removed). The themes and the picture sent to the screen are unchanged, byte for byte.
- Smoother: the Dashboard and Sensors pages are drawn only while they are shown; a slider drag writes the settings once, 200 ms after the last step (also saved at quit and close); the Monitor reads the settings once per frame; the Diagnostics timer file is written at most every 2 seconds.
- Fix: Send test image now restarts the Monitor on every exit and uses the Port field; Import settings refreshes the Quick panel and Smooth switch; the Start button follows the port refresh; the taskkill window no longer flashes; the Theme Editor panel and selection are cleared after a load or import; Windows start-up toggle closes its registry key.
v0.3.9.4 (2026-12-03)
----------------------
- Fix: the CPU temperature helper is installed only from the Program Files folder (it runs as administrator at every logon, so it is never copied from a folder the user can write to). From a portable copy, the button now says so instead of installing.
- Fix: two Monitors started at the same time on a leftover lock file could both think they hold it. A leftover lock is now taken over by one process at a time, and a lock whose process id was reused by another program (any other python.exe) counts as leftover.
- The CPU temperature button and card no longer mention the UAC prompt.
- Removed an unused script (cpu_temp_daemon.py).
v0.3.9.3 (2026-12-03)
----------------------
- Export JSON now makes a .zip with the theme and the pictures it uses (backgrounds, picture boxes); Import JSON reads that .zip, or a plain .json as before. A theme with pictures can be shared as one file. The pictures are checked when imported (only real pictures, saved again as new PNGs) and go into the current theme's folder, so save the theme first.

v0.3.9.2 (2026-12-03)
----------------------
- Wallpaper: Backgrounds, Your picture now makes a wallpaper. Your picture is zoomed until it fills the screen and cut in the middle, never stretched, for the landscape and the portrait screen at once (a 1920x1080 photo is also made portrait from its centre). The wallpaper is not picked or dragged on the canvas; remove it from the widget list. The built-in backgrounds do the same.
- New: Picture box (in the same dialog) adds a picture in a box you can move and resize, as before.
- Fix: after portrait, landscape and back, the Theme Editor drew boxes instead of the theme (it kept the document of the other screen). Each screen now reads its own document.

v0.3.9.1 (2026-12-02)
----------------------
- Fix: in French and Portuguese the Backgrounds button in the Theme Editor header squeezed Save theme. The button is now under the theme name box, always shown, with room in any language.

v0.3.9.0 (2026-12-02)
----------------------
- New: backgrounds. The Theme Editor has a Backgrounds button: six built-in backgrounds (Midnight, Aurora, Grid, Carbon, Glow, Dots), drawn by the app, and Your picture, to use a PNG/JPG/WebP file of your own. They are Image widgets: you can move, resize, fit (stretch, contain, cover) and round them. The picture is copied into the theme folder (as a new PNG, without photo metadata), so the theme stays in one place.
- Save the theme first: a New theme draft has no folder of its own yet, so the editor asks you to save it before adding a picture.
- Limit: Export JSON and Import JSON carry the widgets, not the picture files.

v0.3.8.9 (2026-12-02)
----------------------
- Fix: switching the language (or the app theme) rebuilds the window, and the Theme Editor used to lose the edits not saved yet. They now stay: widgets, selection, name box, orientation and the New theme draft.

v0.3.8.8 (2026-12-02)
----------------------
- Settings: the "Get PawnIO (pawnio.eu)" button stays visible when the driver is installed (it used to disappear), so the official page is always one click away.

v0.3.8.7 (2026-11-28)
----------------------
- Diagnostics: when the USB link to the display is lost (for example a "write timeout"), the log now says why: which chunk of the frame failed and after how many seconds, or the error of a failed open. Until now it only said "link lost". The cause of the rare write timeout is still unknown (it could not be reproduced on the real display), so this version makes the next occurrence explain itself. The Monitor already reconnects by itself after such a loss.

v0.3.8.6 (2026-11-27)
----------------------
- Fix: uninstalling while TURMO was running (window or Monitor open) left the install folder behind, because their files were still in use. The uninstaller now closes the window and the Monitor of this install first, then removes everything.

v0.3.8.5 (2026-11-27)
----------------------
- Fix: "Failed to load Python DLL ... python314.dll" could appear when TURMO started right after an update. The window and the Monitor were single-file programs that unpack themselves into a temporary folder at every start (about 5 seconds); if that folder disappeared in that moment, Windows could not find the DLL. Both are now folders of files like the CPU temperature helper: nothing is unpacked, so the error cannot happen, and TURMO starts faster.
- The installer puts the window in the install folder and the Monitor in its own TURMO-Monitor folder, and removes the old single-file Monitor.

v0.3.8.4 (2026-11-27)
----------------------
- Fix: pressing Update started the installer but TURMO stayed open (its close button only hides it in the tray), so the installer could not close it and asked the user to end it in the Task Manager. TURMO now quits by itself a moment after the installer starts, and the installer closes any copy still running without asking.

v0.3.8.3 (2026-11-27)
----------------------
- New: Settings, in the CPU temperature card, has a "PawnIO driver" row. It says whether the driver is installed (and its version), and when it is missing or older than version 2 it shows a "Get PawnIO (pawnio.eu)" button that opens the official page. The CPU temperature needs this driver.

v0.3.8.2 (2026-11-21)
----------------------
- Fix: with Fahrenheit chosen, the landscape themes showed the number without a letter on the screen (142°). They now show 142°F. Celsius is unchanged.
- Fix: in a short window the Theme Editor squeezed the "IN THIS THEME" list to almost nothing. The left column now scrolls and the list keeps its height.
- The tray menu, the Running/Stopped badges and the port text of the Hardware card now follow the language (English, Français, Português).

v0.3.8.1 (2026-11-21)
----------------------
- Fix: a Monitor that started at the very moment the window scanned the process list could be counted as a second Monitor for one scan (the parent of a brand-new process was unknown).
- Fix: the log clean-up could delete the log the running window was still writing, when a newer log existed.

v0.3.8 (2026-11-21)
--------------------
- Fix: the Update button said a release "has no installer this app can check" for versions with four numbers (v0.3.7.3). It now finds installers named with three or four numbers. Versions before this one still show that message for four-number releases: download those by hand.

v0.3.7.3 (2026-11-20)
----------------------
- Fix: if an old "Start with Windows" entry cannot be rewritten, the switch stays on (it showed off). The test run no longer reads or rewrites the real start-up entry.

v0.3.7.2 (2026-11-20)
----------------------
- "Start with Windows" now starts TURMO Display Control itself (`--startup`): no splash, the window stays hidden in the tray, and the GUI starts the Monitor with no console window. It replaces the v0.3.7.1 `conhost --headless` form. The installer writes the new entry; an older entry is rewritten when the app starts.

v0.3.7.1 (2026-11-20)
----------------------
- Fix: with "Start with Windows" on, a black console window opened at sign-in (the Monitor is a console program). The entry now runs it through `conhost.exe --headless`, so no window appears. The installer writes the new form; an entry written by an older version is rewritten when the app starts.

v0.3.7 (2026-11-20)
--------------------
- Installer: a page before the install explains the administrator rights (one scheduled task, "TURMO CpuTemp Helper", reads the CPU temperature only; the uninstaller removes it).
- The GitHub Actions build (started by hand) signs the Setup only when the SignPath secrets exist, so it can run unsigned until then.

v0.3.6.3 (2026-11-20)
---------------------
- Language / Dark-Light change: the picture of the old window now fades out (about 0.12 s) onto the new one instead of jumping to it. The redraw itself still takes about 1.5 s (Tk lays out about 1000 widgets).

v0.3.6.2 (2026-11-20)
---------------------
- Moving between pages: the old page stays on screen while the new one is drawn, then fades out (about 0.12 s), so cards no longer appear one after the other. Settings > Appearance > "Smooth page changes" (on by default; off: pages change at once). FR/PT texts are drafts.

v0.3.6.1 (2026-11-20)
---------------------
- Language / Dark-Light change: the window is redrawn in about 1.3 s instead of 3.8 s (old pages are dropped by Tk in one call; cards are sized before their page is shown).
- Moving between pages: the Theme Editor is built while the app is idle instead of when first opened (it filled in piece by piece for about 2 s; now about 0.5 s), and every page's cards have their size before the page is first shown.

v0.3.6 (2026-11-20)
-------------------
- Changing the language or the Dark/Light look no longer makes the window vanish: a picture of the window stays on screen while the pages are drawn again (still about 3 seconds, the window is frozen meanwhile).

v0.3.5 (2026-11-20)
-------------------
- Errors in plain words: no internet, timeout, busy server, file in use, disk full. The Update button says "No internet connection." offline. Import/export of settings, screenshot, log export and "Open folder" no longer fail silently.
- An error inside a button or timer is logged and shown once, instead of the button seeming dead.
- Settings: saved atomically; an imported file is checked first (old one kept as settings.json.bak); a damaged file is kept as settings.json.bad instead of being overwritten.
- Settings > Logs: "Write logs" switch (on by default). Off: no log file is written once the settings are read.
- About the texts: about 55 messages (status line, toasts, theme errors) are now translated. FR/PT are drafts.
- Welcome screen: a Language row (English / Français / Português) before Look; the choice applies at once and the screen reappears in that language. FR/PT "Four quick checks" is a draft.
- Clean-up: unused OrganizeButton removed.

v0.3.4 (2026-11-20)
-------------------
- About: the Update button now works. It asks GitHub for the latest release only when pressed; if a newer one exists it offers to download the installer, checks its SHA-256 against the release's SHA256SUMS.txt, then starts it. FR/PT texts are drafts.

v0.3.3 (2026-11-20)
-------------------
- Fix: the tray panel and the Minimalist window showed a dash for the GPU (and the CPU temperature) unless Live Preview was on; they now read the sensors like the Dashboard, also while the window is in the tray.
- Clean build: made from a neutral folder, so the compiled files no longer carry the builder's Windows user name or PC name. No change to the app.

v0.3.2 (2026-11-19)
-------------------
- About: a License row (GPL-3.0-or-later). FR/PT word "Licence" / "Licença" is a draft.

v0.3.1 (2026-11-19)
-------------------
- Licence: TURMO is GPL-3.0-or-later (was labelled MIT). LICENSE, README, THIRD_PARTY_NOTICES.md; the Setup shows the licence and installs both files.

v0.3.0 (2026-11-19)
-------------------
- Log regulator: old logs are removed (7 days and 20 MB by default, Settings > Logs, Clean now, Open folder); one rotating
  startup log.
- USB reconnect: the Monitor never exits on a USB error; it finds the display again by VID:PID 1A86:5722, with a 0.5, 1, 2, 5 s
  backoff and one log line per change. The app shows Connecting, Reconnecting or Not found (chip, Dashboard, Diagnostics,
  Minimalist view, tray tooltip) and a toast when the link is lost and back. Start works with no display plugged in.
- Installer (Inno Setup): copies the app, registers the CPU temperature task, optional start with Windows, upgrade keeps data,
  uninstall removes the task and asks before deleting settings. Proven in Windows Sandbox (install, upgrade, uninstall).
- First start: a welcome dialog (display, CPU temperature helper, Default or Minimalist look) that must be closed with Done.
- Switching Landscape or Portrait changes the display at once, without restarting the Monitor.
- Gallery: your own themes get a picture; the organize icon is on every card and the bin, pencil and copy icons on your own themes only.
- Theme Editor: the layer list moves a widget up or down in the drawing order.
- Version label 8 px on the portrait LCD themes; Serial latency tile in Diagnostics.
- Versions v0.2.2 to v0.2.9.x: see BUILD_HISTORY.md and docs/progress.md.

v0.2.1 (2026-11-18)
-------------------
- Loading screen: the TURMO logo is the progress bar (transparent window, no background). The dark logo is
  wiped white from left to right as 16 real start-up steps complete. About 56 redraws per second measured on the frozen exe, with one short stall of about 170 ms.
- Main window stays hidden until it is fully drawn and the loading screen is gone (no flash, no half-drawn first frame).
- No terminal window at start (the .NET runtime check now runs hidden).
- First Monitor scan no longer freezes the window for about 5 s (one process snapshot).
- Known: the one-file exe unpacks for about 5 s before any splash can show.

v0.2.0 (validated 2026-11-18)
-------------------
- GUI redesign: Dashboard, sidebar, Minimalist view, light/dark window theme, tray quick panel, toasts, Language choice
  (saved, not translated yet), network rates in B/s to GB/s.

v0.1.0 notes (kept as written)
-----------------------------
v0.1.0 DEVELOPMENT (2026-11-14)
-------------------------------

NEW FEATURES:
- Complete GUI application (TURMO-Display-Control.exe) with tkinter
- Monitor worker (TURMO-Monitor.exe) for USB display communication
- 8 built-in themes: cyberpunk-neon, minimal-dark, futuristic-hud, matrix-terminal,
  rgb-gaming, hardware-dashboard, clean-white, custom-blank-canvas
- Theme alias "minimal" resolves to "minimal-dark"
- Theme Editor: drag-drop widget builder (8 widget types)
- Graph Configuration: add/edit/remove custom graphs
- Settings panel: 13 configurable fields with persistence
- Export/Import settings as JSON
- System tray integration (minimize, show, start/stop monitor, exit)
- Startup toggle (Windows Run registry)
- Centralized runtime logging with full traceback capture
- GPU telemetry via pynvml (NVIDIA)
- CPU telemetry via LibreHardwareMonitor (when service running)
- CPU telemetry via psutil (fallback)
- Single-instance mutex for both GUI and worker
- Exclusive COM4 ownership with automatic recovery
- CREATE_NO_WINDOW - no external CMD windows

FIXES:
- BUG-021: GPU telemetry - added pynvml, verified RTX 3050 detection
- BUG-024: Centralized runtime logging - created runtime_logging.py with
  excepthook, thread hook, safe_callback wrapper, worker output capture
- BUG-027: Theme name mismatch - added "minimal" alias in 4 code locations
- Fixed settings port default (COM5 -> COM4)
- Fixed LibreHardwareMonitor provider import in frozen EXE (pythonnet, clr hiddenimports)
- Fixed numpy/pillow in frozen EXE (hiddenimports, vendor bundle)
- Fixed theme directory naming (-320x480/-480x320 suffixes filtered)
- Fixed worker --check to use find_turmo_port() as fallback

VERIFIED:
- All worker CLI flags: --check, --test-image, --theme, --monitor, --high-quality,
  --landscape/--portrait, --gpu-index, --port, --once
- All 8 themes + minimal alias render correctly in frozen EXE
- All 11 GUI settings callbacks function correctly
- COM4 ownership: mutex blocks concurrent instances, releases on exit
- CPU Package temperature via LHM DLL: 53°C detected
- GPU temperature via pynvml: 60°C detected
- Centralized logging captures simulated COM errors, worker crashes, callback exceptions
- GUI launches without crash, initializes mutex, creates tray icon
- Settings persist to %APPDATA%/TURMO/settings.json
- No external CMD windows (CREATE_NO_WINDOW)

PARTIAL:
- Graph Config: settings fields work but toolbar menu item missing
- Theme Editor: fully functional but not tested via GUI button clicks
- Live Preview: pipeline verified in frozen mode, not via GUI button

UNVERIFIED (REQUIRES HARDWARE):
- Physical USB display (VID 1A86, PID 5722) visual confirmation
- LibreHardwareMonitor SERVICE integration (DLL works, service not running)
- Actual sensor data rendering on physical display

KNOWN ISSUES:
- test_gui_buttons.py test suite times out (tkinter mainloop deadlock in test harness)
- Portrait mode preview file permission warning (uses fallback, works)
- LHM service not running on test machine (GUI sensor path untested)

BUILD:
- turmo.spec: onefile, 40.2 MB, pythonnet+clr hiddenimports
- turmo_monitor.spec: onedir, 39.4 MB, pythonnet+clr+libre_panel hiddenimports
- Windows venv: .venv-win with pyinstaller, pillow, numpy, pyserial, psutil, tzdata, pystray, pynvml, pythonnet, libre_panel
- LibreHardwareMonitorLib.dll loaded from C:\Program Files\LibreHardwareMonitor.NET10

ROLLBACK:
- Previous builds overwritten but source preserved in WSL and Windows
- Settings file at %APPDATA%\TURMO\settings.json
- Runtime logs at %LOCALAPPDATA%\TURMO\logs\

NEXT STEPS:
- Physical display acceptance testing
- Mark v0.1.0 STABLE after user confirms all checklist items
- v0.2.0 for feature additions