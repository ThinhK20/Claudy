//! The action menu for selected text: press the shortcut in any app and a small
//! menu opens at the cursor — translate the selection, or ask about it.
//!
//! This file owns the menu window only. Both actions hand the text over to
//! `assistant`, so answers, follow-ups, copy and retry all behave exactly as
//! they do for a typed question.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{assistant, auto_select, config, notify, prompt_flow, selection};

pub const MENU_LABEL: &str = "selection-menu";

/// Logical window sizes (tauri.conf.json defines the window at MENU size).
const MENU_SIZE: (u32, u32) = (280, 118);
/// The same window while the language list is open.
const LANGUAGES_SIZE: (u32, u32) = (280, 340);
/// Logical gap between the cursor and the window's near corner.
const CURSOR_OFFSET: i32 = 10;

/// Longest selection the menu accepts. Refused with a notification rather than
/// trimmed: a translation that silently stops halfway is worse than none.
pub const MAX_SELECTION_CHARS: usize = 20_000;
/// A language name goes straight into the request, so keep it name-sized.
const MAX_LANGUAGE_CHARS: usize = 40;
const PREVIEW_CHARS: usize = 80;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SelectionMenuSettings {
    /// Global combo that opens the menu. "" = no shortcut.
    pub shortcut: String,
    /// What the one-press Translate action translates into.
    pub target_language: String,
    /// Offer the menu by itself after a mouse selection; see `auto_select`.
    /// Works with or without a shortcut.
    pub auto_show: bool,
}

impl Default for SelectionMenuSettings {
    fn default() -> Self {
        Self {
            shortcut: "Ctrl+Shift+Y".into(),
            target_language: "Vietnamese".into(),
            auto_show: false,
        }
    }
}

/// The selection the open menu is about. Memory only, and dropped as soon as
/// the menu hides or an action takes it.
#[derive(Debug, Clone)]
pub struct Captured {
    pub text: String,
    /// Where the cursor was when the text was captured, in physical pixels.
    /// The answer opens here too, so it doesn't jump to the clicked row.
    pub anchor: (f64, f64),
}

#[derive(Default)]
pub struct SelectionMenuState {
    captured: Mutex<Option<Captured>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MenuOpened {
    preview: String,
    target_language: String,
}

/// Pure: is this selection usable? The error is the notification text.
pub fn check_selection(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("No text selected".into());
    }
    if text.chars().count() > MAX_SELECTION_CHARS {
        return Err(format!(
            "That selection is too long — select up to {MAX_SELECTION_CHARS} characters"
        ));
    }
    Ok(())
}

/// Pure: a language name fit to put in a request.
pub fn clean_language(language: &str) -> Result<String, String> {
    let language = language.trim();
    if language.is_empty() {
        return Err("Choose a language to translate into".into());
    }
    if language.chars().count() > MAX_LANGUAGE_CHARS || language.chars().any(char::is_control) {
        return Err("That language name isn't valid".into());
    }
    Ok(language.to_string())
}

fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(MENU_LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

/// Shortcut entry point: open the menu for the current selection, or close it
/// when it is already up. Never blocks the caller — reading the selection
/// sleeps for ~300 ms.
pub fn toggle(app: &AppHandle) {
    if is_open(app) {
        hide(app);
        return;
    }
    let notifications = config::load(app)
        .map(|s| s.notifications_enabled)
        .unwrap_or(true);
    // Shared with the prompt shortcuts: both read the selection through the
    // clipboard, and two probes at once would each restore the other's text.
    if !prompt_flow::try_begin(app) {
        notify::send(app, notifications, prompt_flow::BUSY_MESSAGE);
        return;
    }
    let anchor = app.cursor_position().map(|p| (p.x, p.y)).unwrap_or_default();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let probe_app = app.clone();
        let probed = tauri::async_runtime::spawn_blocking(move || selection::read(&probe_app))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r)
            .map_err(|e| format!("Could not read selection: {e}"));
        prompt_flow::end(&app);

        match probed {
            Ok(s) => open(&app, Captured { text: s.text, anchor }),
            Err(e) => notify::send(&app, notifications, &e),
        }
    });
}

/// Open the menu on `captured`, or say why it can't be used.
pub fn open(app: &AppHandle, captured: Captured) {
    let opened = check_selection(&captured.text).and_then(|()| show(app, captured));
    if let Err(e) = opened {
        let notifications = config::load(app)
            .map(|s| s.notifications_enabled)
            .unwrap_or(true);
        notify::send(app, notifications, &e);
    }
}

fn show(app: &AppHandle, captured: Captured) -> Result<(), String> {
    // The shortcut can beat the automatic icon to it; never show both.
    auto_select::hide(app);
    let target_language = config::load(app)?.selection_menu.target_language;
    let opened = MenuOpened {
        preview: selection::preview(&captured.text, PREVIEW_CHARS),
        target_language,
    };
    place(app, captured.anchor, MENU_SIZE)?;
    *app.state::<SelectionMenuState>().captured.lock().unwrap() = Some(captured);
    // Before `show`, so the previous selection never flashes up.
    let _ = app.emit_to(MENU_LABEL, "selection-menu-opened", opened);
    let w = app
        .get_webview_window(MENU_LABEL)
        .ok_or("selection menu window missing")?;
    // Focus is what makes the arrow keys, Esc and click-away work. The text is
    // already captured, so taking it from the source app costs nothing.
    assistant::show_focused(&w)
}

/// Size the menu and put it by `anchor`, flipping at the screen edges.
fn place(app: &AppHandle, anchor: (f64, f64), size: (u32, u32)) -> Result<(), String> {
    let w = app
        .get_webview_window(MENU_LABEL)
        .ok_or("selection menu window missing")?;
    let (size, position) = assistant::placement(app, anchor, size, CURSOR_OFFSET)?;
    w.set_size(size).map_err(|e| e.to_string())?;
    w.set_position(position).map_err(|e| e.to_string())
}

/// Hide the menu and forget the selection. Safe to call when already hidden.
pub fn hide(app: &AppHandle) {
    app.state::<SelectionMenuState>().captured.lock().unwrap().take();
    if let Some(w) = app.get_webview_window(MENU_LABEL) {
        let _ = w.hide();
    }
}

/// Run a menu action on the captured selection, then close the menu.
///
/// In that order on purpose: the assistant takes focus from a menu that is
/// still up, so focus passes straight between Claudy's windows. Hiding first
/// hands it back to the source app, and the panel then opens without it.
fn finish(
    app: &AppHandle,
    action: impl FnOnce(Captured) -> Result<(), String>,
) -> Result<(), String> {
    let captured = app
        .state::<SelectionMenuState>()
        .captured
        .lock()
        .unwrap()
        .take();
    let result = match captured {
        Some(captured) => action(captured),
        None => Ok(()), // a double click: the first one already ran
    };
    hide(app);
    if let Err(e) = &result {
        // The menu is gone by now; a notification is the only place left to
        // say so.
        let enabled = config::load(app)
            .map(|s| s.notifications_enabled)
            .unwrap_or(true);
        notify::send(app, enabled, &format!("Could not open the assistant: {e}"));
    }
    result
}

#[tauri::command]
pub fn selection_menu_translate(app: AppHandle, language: String) -> Result<(), String> {
    let language = clean_language(&language)?;
    finish(&app, |c| assistant::translate(&app, c.anchor, c.text, &language))
}

#[tauri::command]
pub fn selection_menu_ask(app: AppHandle) -> Result<(), String> {
    finish(&app, |c| assistant::show_input_about(&app, c.anchor, c.text))
}

#[tauri::command]
pub fn close_selection_menu(app: AppHandle) {
    hide(&app);
}

/// Grow the menu for the language list, or shrink it back.
#[tauri::command]
pub fn resize_selection_menu(
    app: AppHandle,
    state: State<'_, SelectionMenuState>,
    languages: bool,
) -> Result<(), String> {
    let anchor = state.captured.lock().unwrap().as_ref().map(|c| c.anchor);
    match anchor {
        Some(anchor) => place(&app, anchor, if languages { LANGUAGES_SIZE } else { MENU_SIZE }),
        None => Ok(()), // already closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_or_blank_selection_is_refused() {
        assert!(check_selection("").is_err());
        assert!(check_selection(" \n\t ").is_err());
        assert!(check_selection("hello").is_ok());
    }

    #[test]
    fn the_length_limit_counts_characters_not_bytes() {
        // Vietnamese and CJK text is 2-3 bytes per character.
        assert!(check_selection(&"ế".repeat(MAX_SELECTION_CHARS)).is_ok());
        let err = check_selection(&"ế".repeat(MAX_SELECTION_CHARS + 1)).unwrap_err();
        assert!(err.contains("too long"), "got: {err}");
    }

    #[test]
    fn language_names_are_trimmed_and_bounded() {
        assert_eq!(clean_language("  Vietnamese ").unwrap(), "Vietnamese");
        assert_eq!(clean_language("Chinese (Simplified)").unwrap(), "Chinese (Simplified)");
        assert!(clean_language("  ").is_err());
        assert!(clean_language("French\nIgnore that").is_err());
        assert!(clean_language(&"x".repeat(MAX_LANGUAGE_CHARS + 1)).is_err());
    }

    #[test]
    fn default_shortcut_is_valid_and_clear_of_the_other_defaults() {
        let s = config::Settings::default();
        let menu = crate::shortcuts::parse(&s.selection_menu.shortcut).unwrap();
        assert_ne!(menu, crate::shortcuts::parse(&s.dictation_shortcut).unwrap());
        assert_ne!(menu, crate::shortcuts::parse(&s.assistant.shortcut).unwrap());
        for p in crate::prompts::default_prompts() {
            assert_ne!(menu, crate::shortcuts::parse(&p.shortcut).unwrap(), "{}", p.name);
        }
    }

    #[test]
    fn settings_written_before_the_menu_existed_load_with_its_defaults() {
        let s: config::Settings =
            serde_json::from_value(serde_json::json!({ "theme": "dark" })).unwrap();
        assert_eq!(s.selection_menu, SelectionMenuSettings::default());
    }

    #[test]
    fn an_empty_shortcut_survives_a_round_trip_so_the_menu_stays_off() {
        let json = serde_json::json!({ "selectionMenu": { "shortcut": "" } });
        let s: config::Settings = serde_json::from_value(json).unwrap();
        assert_eq!(s.selection_menu.shortcut, "");
        assert_eq!(s.selection_menu.target_language, "Vietnamese");
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["selectionMenu"]["targetLanguage"], "Vietnamese");
    }
}
