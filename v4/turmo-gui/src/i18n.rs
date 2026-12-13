//! Interface language (English, French, Portuguese). The English text is the key, as in the Python GUI's i18n.py:
//! `tr("Start")` returns the translation, or the English text when there is none (and logs it once).
use crate::i18n_table::TABLE;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock, atomic::{AtomicU8, Ordering::Relaxed}};

/// (code stored in settings.json, name shown in its own language)
pub const LANGS: [(&str, &str); 3] = [("en", "English"), ("fr", "Français"), ("pt", "Português")];
static LANG: AtomicU8 = AtomicU8::new(0);

pub fn code() -> &'static str { LANGS[LANG.load(Relaxed) as usize].0 }
pub fn set(code: &str) { if let Some(i) = LANGS.iter().position(|l| l.0 == code) { LANG.store(i as u8, Relaxed); } }

/// Start-up language: `TURMO_LANG` (capture helper), else `language` in settings.json, else English.
pub fn init() {
    let saved = crate::settings_page::raw()["language"].as_str().map(str::to_string);
    if let Some(c) = std::env::var("TURMO_LANG").ok().or(saved) { set(&c); }
}

/// (title, question, yes, no) of the confirmation, written in the language that is offered (v3 LANGUAGE_PROMPT).
pub fn prompt(code: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    match code {
        "fr" => ("Langue", "Passer la langue en français ?", "Oui", "Non"),
        "pt" => ("Idioma", "Mudar o idioma para português?", "Sim", "Não"),
        _ => ("Language", "Change the language to English?", "Yes", "No"),
    }
}

fn map() -> &'static HashMap<&'static str, (&'static str, &'static str)> {
    static M: OnceLock<HashMap<&str, (&str, &str)>> = OnceLock::new();
    M.get_or_init(|| TABLE.iter().map(|&(en, fr, pt)| (en, (fr, pt))).collect())
}

/// Translated text for the current language; the English text itself when there is none.
pub fn tr(s: &str) -> &str { lookup(LANG.load(Relaxed), s) }

fn lookup(l: u8, s: &str) -> &str {
    if l == 0 { return s; }
    match map().get(s) {
        Some(&(fr, pt)) => if l == 1 { fr } else { pt },
        None => { missing(l, s); s }
    }
}

/// `tr` for a text with `{name}` holes, filled after the translation.
pub fn trf(template: &str, args: &[(&str, &str)]) -> String {
    let mut s = tr(template).to_string();
    for (k, v) in args { s = s.replace(&format!("{{{k}}}"), v); }
    s
}

fn missing(l: u8, s: &str) {
    static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    if !s.chars().any(char::is_alphabetic) { return; }
    let mut g = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if g.get_or_insert_with(HashSet::new).insert(s.to_string()) { crate::guilog::line(&format!("i18n missing [{}]: {s}", LANGS[l as usize].0)); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holes(s: &str) -> Vec<String> {
        let mut v: Vec<String> = s.split('{').skip(1).filter_map(|r| r.split('}').next()).map(str::to_string).collect();
        v.sort();
        v
    }

    #[test]
    fn every_entry_has_three_languages_with_the_same_holes() {
        for &(en, fr, pt) in TABLE {
            assert!(!en.is_empty() && !fr.is_empty() && !pt.is_empty(), "empty text for {en:?}");
            assert_eq!((holes(en), holes(en)), (holes(fr), holes(pt)), "holes differ for {en:?}");
        }
        assert_eq!(map().len(), TABLE.len(), "a key appears twice");
    }

    #[test]
    fn falls_back_to_english_and_fills_holes() {
        assert_eq!((lookup(0, "Quit"), lookup(1, "Quit"), lookup(2, "Quit")), ("Quit", "Quitter", "Sair"));
        assert_eq!(lookup(1, "no such text zz"), "no such text zz");
        assert_eq!(trf("Saved {x}.", &[("x", "a")]), "Saved a."); // the language is English in the tests
    }

    /// Every `tr("...")` / `trf("...", ...)` in the sources names a text that is in the table.
    #[test]
    fn every_translated_text_in_the_sources_is_in_the_table() {
        let files = [include_str!("main.rs"), include_str!("about_page.rs"), include_str!("diagnostics_page.rs"), include_str!("gallery.rs"),
                     include_str!("graph_page.rs"), include_str!("settings_page.rs"), include_str!("theme_editor.rs"), include_str!("tray.rs"), include_str!("startup.rs")];
        let mut bad = vec![];
        let mut n = 0;
        for src in files {
            for call in ["tr(\"", "trf(\""] {
                for (at, _) in src.match_indices(call) {
                    if src[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') { continue; } // e.g. `str(` or `entry(`
                    let (mut lit, mut chars) = (String::new(), src[at + call.len()..].chars());
                    while let Some(c) = chars.next() {
                        match c {
                            '"' => break,
                            '\\' => match chars.next() { Some('n') => lit.push('\n'), Some(o) => lit.push(o), None => break },
                            c => lit.push(c),
                        }
                    }
                    n += 1;
                    if !map().contains_key(lit.as_str()) { bad.push(lit); }
                }
            }
        }
        assert!(n > 100, "the scan found only {n} calls");
        assert!(bad.is_empty(), "not in the table ({} of {n}):\n{}", bad.len(), bad.join("\n"));
    }
}
