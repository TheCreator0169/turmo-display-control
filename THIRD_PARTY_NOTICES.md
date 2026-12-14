# Third-party notices

TURMO is GPL-3.0-or-later (`LICENSE`). The programs include the parts below. Source code of TURMO: this repository, at the tag of the version you have.

| Part | Licence | Where |
|---|---|---|
| libre_panel (theme format, renderer logic, sensor names and display protocol, ported to Rust). Its own credits: turing-smart-screen-python, SPUR II, InfoPanel, liquidctl and others | GPL-3.0-or-later | `turmo-monitor\src` (ports); themes in `themes\` |
| Rust crates: eframe / egui, ab_glyph, tiny-skia, png, serde_json, zip and their dependencies (about 200 crates) | mostly MIT or Apache-2.0; also Zlib, BSD-2/3-Clause, ISC, Unicode-3.0, BSL-1.0, Unlicense, 0BSD, CC0-1.0, MIT-0 | built into `turmo-gui.exe`, `turmo-monitor.exe`, `turmo-helper.exe`; the exact list and versions are in each `Cargo.lock` |
| Fonts of egui (Hack, Ubuntu-Light, NotoEmoji, emoji-icon-font, egui-icons) | MIT (Hack, emoji-icon-font), Ubuntu Font Licence 1.0, OFL-1.1 (NotoEmoji), their licence texts are in the crate | built into `turmo-gui.exe` through the `epaint_default_fonts` crate |
| Fonts Barlow, Barlow Condensed | SIL OFL 1.1 | `turmo-monitor\assets\fonts`, built into `turmo-monitor.exe` |
| Font JetBrains Mono | SIL OFL 1.1 | `turmo-monitor\assets\fonts`, built into `turmo-monitor.exe` |
| Font Liberation Sans | SIL OFL 1.1 | `turmo-monitor\assets\fonts`, built into `turmo-monitor.exe` |
| PawnIO module IntelMSR (`IntelMSR.bin`, built from `IntelMSR.p`, by namazso) | LGPL-2.1; source: https://github.com/namazso/PawnIO.Modules | `turmo-helper\modules`, built into `turmo-helper.exe` |

The PawnIO **driver** (by namazso, https://pawnio.eu, source https://github.com/namazso/PawnIO) is **not** shipped. TURMO reads the CPU temperature through it when the user has installed it from the official source. Its licence is its own.

Windows fonts (Segoe UI, Segoe MDL2 Assets) are read from the user's Windows installation; TURMO does not copy them.

This list is made by hand from the files of the repository; it is not legal advice.
