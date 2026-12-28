//! The language of Bycord's own screens.
//!
//! The English text is the key, so the code keeps upstream's strings and a text upstream rewords goes back to English
//! instead of showing a translation of something else. Drawing helpers call [`tr`], which only translates between
//! [`scope`] and its drop: Discord's own text and what plugins draw in chat never pass through the dictionary.
//!
//! In a key, each `{}` matches any text. In its translation, `{0}`, `{1}`... put the matches back.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::api::{SharedString, settings_model};

pub const KEY: &str = "bycordLanguage";

const UNKNOWN: u8 = 0;
const ENGLISH: u8 = 1;
const PORTUGUESE: u8 = 2;

const SEPARATOR: &str = " • ";
const LONGEST: usize = 0x4000;

static LANGUAGE: AtomicU8 = AtomicU8::new(UNKNOWN);

thread_local! {
    static TRANSLATING: Cell<bool> = const { Cell::new(false) };
    #[cfg(test)]
    static TEST_PORTUGUESE: Cell<bool> = const { Cell::new(false) };
}

struct Pattern {
    pieces: Vec<&'static str>,
    text: &'static str,
}

struct Dictionary {
    exact: HashMap<&'static str, &'static str>,
    patterns: Vec<Pattern>,
}

fn dictionary() -> &'static Dictionary {
    static DICTIONARY: OnceLock<Dictionary> = OnceLock::new();
    DICTIONARY.get_or_init(|| {
        let mut out = Dictionary {
            exact: HashMap::new(),
            patterns: Vec::new(),
        };
        // The interface comes last, so its wording wins over a plugin's for the same text.
        for source in [include_str!("plugins.pt.json"), include_str!("interface.pt.json")] {
            let entries: BTreeMap<String, String> = match serde_json::from_str(source) {
                Ok(entries) => entries,
                Err(error) => {
                    crate::log(&format!("language: a dictionary could not be read: {error}"));
                    continue;
                }
            };
            for (english, text) in entries {
                let (english, text): (&'static str, &'static str) = (english.leak(), text.leak());
                if english.contains("{}") {
                    let pieces = english.split("{}").collect();
                    out.patterns.push(Pattern { pieces, text });
                } else {
                    out.exact.insert(english, text);
                }
            }
        }
        // The pattern that says the most goes first: "Imported {} settings and {} backup items." also ends like
        // "Imported {} backup items.".
        out.patterns
            .sort_by_key(|pattern| std::cmp::Reverse(pattern.pieces.iter().map(|piece| piece.len()).sum::<usize>()));
        out
    })
}

#[cfg(windows)]
fn system_is_portuguese() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    const PRIMARY_LANGUAGE: u16 = 0x3ff;
    const LANG_PORTUGUESE: u16 = 0x16;
    // SAFETY: the call takes nothing and only returns the language id.
    unsafe { GetUserDefaultUILanguage() & PRIMARY_LANGUAGE == LANG_PORTUGUESE }
}

#[cfg(not(windows))]
fn system_is_portuguese() -> bool {
    std::env::var("LANG").is_ok_and(|lang| lang.starts_with("pt"))
}

fn choose(setting: Option<&str>, system_is_portuguese: impl FnOnce() -> bool) -> u8 {
    match setting {
        Some("pt") => PORTUGUESE,
        Some("en") => ENGLISH,
        _ if system_is_portuguese() => PORTUGUESE,
        _ => ENGLISH,
    }
}

/// What the language setting holds: `auto`, `pt` or `en`.
pub fn setting() -> &'static str {
    match settings_model::value(KEY).as_ref().and_then(|value| value.as_str()) {
        Some("pt") => "pt",
        Some("en") => "en",
        _ => "auto",
    }
}

#[cfg(test)]
pub fn portuguese() -> bool {
    TEST_PORTUGUESE.get()
}

#[cfg(not(test))]
pub fn portuguese() -> bool {
    let mut language = LANGUAGE.load(Ordering::Relaxed);
    if language == UNKNOWN {
        language = choose(Some(setting()), system_is_portuguese);
        LANGUAGE.store(language, Ordering::Relaxed);
    }
    language == PORTUGUESE
}

fn on_setting_changed(key: &str) {
    if key == KEY {
        LANGUAGE.store(UNKNOWN, Ordering::Relaxed);
        crate::components::settings::apply_section_location();
    }
}

pub fn register() {
    settings_model::on_change(on_setting_changed);
}

/// While it lives, what this thread draws is one of Bycord's own screens.
pub struct Scope(bool);

pub fn scope() -> Scope {
    Scope(TRANSLATING.replace(true))
}

/// Inside a [`scope`], a part that shows names as they are written, such as a list of plugins.
#[cfg(windows)]
pub fn names() -> Scope {
    Scope(TRANSLATING.replace(false))
}

impl Drop for Scope {
    fn drop(&mut self) {
        TRANSLATING.set(self.0);
    }
}

fn captures<'a>(pattern: &Pattern, text: &'a str) -> Option<Vec<&'a str>> {
    let (first, rest) = pattern.pieces.split_first()?;
    let (last, middle) = rest.split_last()?;
    let mut left = text.strip_prefix(first)?.strip_suffix(last)?;
    let mut found = Vec::with_capacity(rest.len());
    for piece in middle {
        let (before, after) = left.split_once(piece)?;
        found.push(before);
        left = after;
    }
    found.push(left);
    // Text joined by the separator is looked up one part at a time.
    found.iter().all(|value| !value.contains(SEPARATOR)).then_some(found)
}

fn fill(text: &str, values: &[&str]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut left = text;
    while let Some((before, after)) = left.split_once('{') {
        out.push_str(before);
        match after
            .split_once('}')
            .map(|(index, rest)| (index.parse::<usize>(), rest))
        {
            Some((Ok(index), rest)) => {
                let value = values.get(index).copied().unwrap_or_default();
                out.push_str(dictionary().exact.get(value).copied().unwrap_or(value));
                left = rest;
            }
            _ => {
                out.push('{');
                left = after;
            }
        }
    }
    out.push_str(left);
    out
}

fn look_up(text: &str) -> Option<Cow<'static, str>> {
    let words = text.trim();
    if words.is_empty() || words.len() > LONGEST {
        return None;
    }
    let dictionary = dictionary();
    let found: Cow<'static, str> = if let Some(&found) = dictionary.exact.get(words) {
        found.into()
    } else if let Some((pattern, values)) = dictionary
        .patterns
        .iter()
        .find_map(|pattern| Some((pattern, captures(pattern, words)?)))
    {
        fill(pattern.text, &values).into()
    } else if words.contains(SEPARATOR) {
        let parts: Vec<&str> = words.split(SEPARATOR).collect();
        let translated: Vec<Option<Cow<str>>> = parts.iter().map(|part| look_up(part)).collect();
        if translated.iter().all(Option::is_none) {
            return None;
        }
        let parts = parts
            .into_iter()
            .zip(&translated)
            .map(|(part, translated)| translated.as_deref().unwrap_or(part));
        parts.collect::<Vec<_>>().join(SEPARATOR).into()
    } else {
        return None;
    };
    // Button labels carry spaces that leave room for their icon.
    if words.len() == text.len() {
        return Some(found);
    }
    let start = text.len() - text.trim_start().len();
    let end = start + words.len();
    Some(format!("{}{found}{}", &text[..start], &text[end..]).into())
}

/// `text` in the chosen language, on any thread and screen.
pub fn always(text: &str) -> Cow<'_, str> {
    portuguese()
        .then(|| look_up(text))
        .flatten()
        .unwrap_or(Cow::Borrowed(text))
}

/// The Portuguese for `text` whatever the chosen language, or `None` when it has none.
pub fn in_portuguese(text: &str) -> Option<Cow<'static, str>> {
    look_up(text)
}

/// [`always`] for text the host keeps a pointer to. Only whole texts, never patterns.
pub fn fixed(text: &'static str) -> &'static str {
    match portuguese() {
        true => dictionary().exact.get(text).copied().unwrap_or(text),
        false => text,
    }
}

/// `text` in the chosen language while one of Bycord's screens draws, else `text`.
pub fn tr(text: &str) -> Cow<'_, str> {
    match TRANSLATING.get() {
        true => always(text),
        false => Cow::Borrowed(text),
    }
}

/// [`tr`] for a `SharedString`, which it takes over.
pub fn shared(text: SharedString) -> SharedString {
    if !TRANSLATING.get() || !portuguese() {
        return text;
    }
    // SAFETY: `text` is a live SharedString for the whole call.
    let bytes = unsafe { SharedString::bytes_at((&raw const text).cast(), LONGEST) };
    let Some(translated) = bytes
        .ok()
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(look_up)
    else {
        return text;
    };
    let translated = SharedString::owned(&translated);
    // SAFETY: a SharedString is three words, and nothing uses the original after this.
    unsafe { SharedString::release(std::mem::transmute::<SharedString, [usize; 3]>(text)) };
    translated
}

// Rough advance widths, enough to compare two labels in the same font.
fn advance(text: &str) -> f32 {
    text.trim()
        .chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | 'í' | '.' | ',' | '\'' | '!' | ':' => 0.26,
            ' ' | 'f' | 't' | 'r' | 'I' | '-' | '(' | ')' => 0.34,
            'm' | 'w' | 'M' | 'W' => 0.86,
            'A'..='Z' => 0.68,
            _ => 0.56,
        })
        .sum()
}

/// The width of `label` once [`tr`] changes it, from the `width` measured for the English text.
pub fn label_width(label: &str, width: f32) -> f32 {
    match tr(label) {
        Cow::Borrowed(same) if std::ptr::eq(same, label) => width,
        translated => width * advance(&translated) / advance(label).max(0.1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Portuguese;

    impl Portuguese {
        fn new() -> Self {
            TEST_PORTUGUESE.set(true);
            Portuguese
        }
    }

    impl Drop for Portuguese {
        fn drop(&mut self) {
            TEST_PORTUGUESE.set(false);
        }
    }

    fn entries(source: &str) -> BTreeMap<String, String> {
        serde_json::from_str(source).unwrap()
    }

    #[test]
    fn the_setting_beats_the_system_language() {
        assert_eq!(choose(Some("en"), || true), ENGLISH);
        assert_eq!(choose(Some("pt"), || false), PORTUGUESE);
        assert_eq!(choose(Some("auto"), || true), PORTUGUESE);
        assert_eq!(choose(Some("auto"), || false), ENGLISH);
        assert_eq!(choose(None, || false), ENGLISH);
        assert!([PORTUGUESE, ENGLISH].contains(&choose(None, system_is_portuguese)));
    }

    #[test]
    fn only_bycord_screens_are_translated() {
        let _portuguese = Portuguese::new();
        assert_eq!(tr("Themes"), "Themes");
        {
            let _outer = scope();
            {
                let _inner = scope();
                assert_eq!(tr("Themes"), "Temas");
            }
            #[cfg(windows)]
            {
                let _names = names();
                assert_eq!(tr("Themes"), "Themes");
            }
            assert_eq!(tr("Themes"), "Temas");
        }
        assert_eq!(tr("Themes"), "Themes");
        assert_eq!(always("Themes"), "Temas");
    }

    #[test]
    fn english_and_unknown_text_stay_as_they_are() {
        assert_eq!(always("Themes"), "Themes");
        let _portuguese = Portuguese::new();
        let _scope = scope();
        for text in ["", " ", "Some text nobody translated", "{}", "• •"] {
            assert_eq!(tr(text), text);
        }
        assert_eq!(fixed("Some text nobody translated"), "Some text nobody translated");
    }

    #[test]
    fn patterns_spaces_and_joined_parts_survive() {
        let _portuguese = Portuguese::new();
        assert_eq!(
            always("There are 3 updates available."),
            "Há 3 atualizações disponíveis."
        );
        assert_eq!(
            always("\u{2003}\u{2002}Edit QuickCSS"),
            "\u{2003}\u{2002}Editar QuickCSS"
        );
        assert_eq!(
            always("5 minutes ago • 2 commits available"),
            "há 5 minutos • 2 commits disponíveis"
        );
        assert_eq!(
            always("Imported 3 settings and 2 backup items."),
            "3 configurações e 2 itens do backup importados."
        );
        assert_eq!(
            always("Import failed: something odd."),
            "A importação falhou: something odd."
        );
    }

    #[test]
    fn a_label_width_follows_its_translation() {
        assert_eq!(label_width("Edit QuickCSS", 88.0), 88.0);
        let _portuguese = Portuguese::new();
        let _scope = scope();
        assert!(label_width("\u{2003}\u{2002}Edit QuickCSS", 88.0) > 88.0);
        assert_eq!(label_width("Nobody translated this", 50.0), 50.0);
    }

    #[test]
    fn every_translation_is_filled_and_uses_only_what_its_key_matches() {
        for source in [include_str!("interface.pt.json"), include_str!("plugins.pt.json")] {
            for (english, text) in entries(source) {
                assert_eq!(english, english.trim(), "spaces around {english:?}");
                assert!(!text.trim().is_empty(), "{english:?} has no translation");
                let slots = english.matches("{}").count();
                for index in 0..10 {
                    let used = text.contains(&format!("{{{index}}}"));
                    assert!(
                        slots == 0 || used == (index < slots),
                        "{english:?} has {slots} slots, its translation does not match"
                    );
                }
                assert!(
                    slots == 0 || !english.starts_with("{}") || english.len() > 4,
                    "{english:?} matches too much"
                );
            }
        }
    }
}
