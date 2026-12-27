//! Automatic mode for the selection menu: select text with the mouse and a
//! small Claudy icon appears beside it; clicking the icon opens the menu. With
//! "open directly" on, the menu itself appears instead.
//!
//! Off by default, and nothing here runs until it is switched on.
//!
//! The selection is read through UI Automation only — never the Ctrl+C probe
//! that the shortcut uses. That probe is fine when the user asks for it, but
//! fired after every selection it would interrupt a command running in a
//! terminal and wipe a copied image. An app that doesn't expose its text just
//! shows nothing, and the shortcut still works there.
//!
//! Everything platform-specific is in `windows.rs`; this file is the gesture
//! rules, the icon window and the lifecycle.
#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

use crate::selection_menu::{self, Captured};
use crate::{assistant, config, notify};

#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(not(windows))]
#[path = "unsupported.rs"]
mod platform;

pub const CHIP_LABEL: &str = "selection-chip";
/// Logical window size, matching tauri.conf.json.
const CHIP_SIZE: (u32, u32) = (36, 36);
const CHIP_OFFSET: i32 = 10;
/// How long an ignored icon or menu stays up.
const LIFETIME: Duration = Duration::from_secs(4);
/// How long the menu stays after that once the pointer leaves it.
const HOVER_GRACE: Duration = Duration::from_secs(1);
/// The app needs a moment after the button comes up to settle its selection.
const SETTLE: Duration = Duration::from_millis(90);

const MULTI_CLICK: Duration = Duration::from_millis(500);
const MULTI_CLICK_SLOP: i32 = 4;
/// Shorter drags are shaky clicks.
const MIN_DRAG: i32 = 6;
/// How far from the selected text a drag may start or end and still be the one
/// that selected it.
const NEAR_TEXT: f64 = 24.0;

/// Physical screen pixels.
pub type Point = (i32, i32);

/// What the mouse hook reports. Moves are never sent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Down(Point),
    Up(Point),
    /// Scrolling or another button: whatever the icon pointed at has moved on.
    Other(Point),
}

/// A mouse action that may have selected text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gesture {
    pub from: Point,
    pub to: Point,
}

/// Tells selecting apart from clicking.
#[derive(Default)]
pub struct Gestures {
    down: Option<Point>,
    last_down: Option<(Point, Instant)>,
    clicks: u32,
}

impl Gestures {
    pub fn down(&mut self, at: Point, now: Instant) {
        let repeat = self.last_down.is_some_and(|(p, t)| {
            now.duration_since(t) <= MULTI_CLICK && distance(p, at) <= MULTI_CLICK_SLOP
        });
        self.clicks = if repeat { self.clicks + 1 } else { 1 };
        self.down = Some(at);
        self.last_down = Some((at, now));
    }

    /// `Some` for a drag, or a double/triple click (word/paragraph).
    pub fn up(&mut self, at: Point) -> Option<Gesture> {
        let from = self.down.take()?;
        (distance(from, at) >= MIN_DRAG || self.clicks >= 2).then_some(Gesture { from, to: at })
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

fn distance(a: Point, b: Point) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// Where a line of selected text is on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Did this gesture make the selection covering `lines`? Dragging a scrollbar
/// or a title bar also ends with text selected — text selected earlier. Not
/// every app reports where its text is; those get the benefit of the doubt.
pub fn made_selection(gesture: &Gesture, lines: &[Rect]) -> bool {
    let near = |p: Point| {
        let (x, y) = (p.0 as f64, p.1 as f64);
        lines.iter().any(|r| {
            x >= r.x - NEAR_TEXT
                && x <= r.x + r.w + NEAR_TEXT
                && y >= r.y - NEAR_TEXT
                && y <= r.y + r.h + NEAR_TEXT
        })
    };
    lines.is_empty() || near(gesture.from) || near(gesture.to)
}

/// Where a window was put, in physical pixels. Remembered because asking the
/// window can answer (0, 0) right after a move, and a press on it would then
/// count as a click elsewhere.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    position: Point,
    size: (u32, u32),
}

impl Bounds {
    pub fn new(position: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> Self {
        Self { position: (position.x, position.y), size: (size.width, size.height) }
    }

    pub fn contains(&self, p: Point) -> bool {
        let (dx, dy) = (p.0 - self.position.0, p.1 - self.position.1);
        (0..self.size.0 as i32).contains(&dx) && (0..self.size.1 as i32).contains(&dy)
    }
}

/// What a selection brought up, as the watcher sees it.
enum Popup {
    Icon(Bounds),
    /// `selection_menu` knows where it is: it changes size.
    Menu,
}

impl Popup {
    /// Is this input for the popup's own webview, rather than for the app
    /// underneath? Scrolling counts for the menu, which has a list to scroll.
    fn owns(&self, app: &AppHandle, input: Input) -> bool {
        match (self, input) {
            (Self::Icon(bounds), Input::Down(p)) => bounds.contains(p) && is_shown(app),
            (Self::Menu, Input::Down(p) | Input::Other(p)) => {
                selection_menu::passive_contains(app, p)
            }
            _ => false,
        }
    }

    /// Never closes the menu while the pointer is on it.
    fn in_use(&self, app: &AppHandle) -> bool {
        matches!(self, Self::Menu)
            && app.cursor_position().is_ok_and(|p| {
                selection_menu::passive_contains(app, (p.x.round() as i32, p.y.round() as i32))
            })
    }

    fn hide(&self, app: &AppHandle) {
        match self {
            Self::Icon(_) => hide(app),
            Self::Menu => selection_menu::hide_passive(app),
        }
    }
}

struct Running {
    alive: Arc<AtomicBool>,
    /// Dropping it removes the hook, which ends the worker too.
    _hook: platform::Hook,
}

#[derive(Default)]
pub struct AutoSelectState {
    running: Mutex<Option<Running>>,
    /// The text the visible icon is about. Memory only, dropped with the icon.
    captured: Mutex<Option<Captured>>,
}

/// One-time window setup, plus starting the watcher if the user has it on.
pub fn init(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(CHIP_LABEL) {
        // Like the dictation pill: showing it must never take focus, or the
        // app being read would lose its selection highlight.
        let _ = w.set_focusable(false);
    }
    let settings = config::load(app).unwrap_or_default();
    if settings.selection_menu.auto_show {
        if let Err(e) = apply(app, true) {
            notify::send(app, true, &format!("The menu can't open by itself: {e}"));
        }
    }
}

/// Start or stop watching. Does nothing when already in that state.
///
/// Stopping only signals: this can run on the main thread, and the worker may
/// be waiting on that same thread to move the icon.
pub fn apply(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let state = app.state::<AutoSelectState>();
    let mut running = state.running.lock().unwrap();
    if !enabled {
        if let Some(r) = running.take() {
            r.alive.store(false, Ordering::SeqCst);
        }
        return Ok(());
    }
    if running.is_some() {
        return Ok(());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let hook = platform::Hook::install(tx)?;
    let alive = Arc::new(AtomicBool::new(true));
    let (app, worker_alive) = (app.clone(), alive.clone());
    std::thread::Builder::new()
        .name("auto-select".into())
        .spawn(move || watch(&app, &rx, &worker_alive))
        .map_err(|e| e.to_string())?;
    *running = Some(Running { alive, _hook: hook });
    Ok(())
}

fn watch(app: &AppHandle, rx: &Receiver<Input>, alive: &AtomicBool) {
    let reader = match platform::Reader::new() {
        Ok(r) => r,
        Err(e) => {
            notify::send(app, true, &format!("The menu can't open by itself: {e}"));
            return;
        }
    };
    let mut gestures = Gestures::default();
    // With when to hide it.
    let mut popup: Option<(Popup, Instant)> = None;
    let mut pending: Option<Input> = None;
    loop {
        let input = match (pending.take(), &popup) {
            (Some(input), _) => input,
            (None, None) => match rx.recv() {
                Ok(input) => input,
                Err(_) => break,
            },
            (None, Some((shown, hide_at))) => {
                match rx.recv_timeout(hide_at.saturating_duration_since(Instant::now())) {
                    Ok(input) => input,
                    Err(RecvTimeoutError::Timeout) => {
                        if shown.in_use(app) {
                            popup = popup.map(|(p, _)| (p, Instant::now() + HOVER_GRACE));
                        } else {
                            shown.hide(app);
                            popup = None;
                        }
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        };
        if !alive.load(Ordering::SeqCst) {
            break;
        }
        if popup.as_ref().is_some_and(|(p, _)| p.owns(app, input)) {
            gestures.reset();
            continue;
        }
        let gesture = match input {
            Input::Up(p) => gestures.up(p),
            Input::Down(p) => {
                gestures.down(p, Instant::now());
                None
            }
            Input::Other(_) => None,
        };
        let Some(gesture) = gesture else {
            if !matches!(input, Input::Up(_)) {
                if let Some((shown, _)) = popup.take() {
                    shown.hide(app);
                }
            }
            continue;
        };

        std::thread::sleep(SETTLE);
        // The user has already moved on (the first half of a triple click,
        // say): deal with that instead of showing an icon late.
        pending = rx.try_recv().ok();
        if pending.is_some() {
            continue;
        }
        let Some(text) = reader.read(&gesture) else { continue };
        pending = rx.try_recv().ok();
        if pending.is_some() || !alive.load(Ordering::SeqCst) {
            continue;
        }
        let anchor = (gesture.to.0 as f64, gesture.to.1 as f64);
        let captured = Captured { text, anchor };
        let directly = config::load(app).is_ok_and(|s| s.selection_menu.open_directly);
        let shown = if directly {
            selection_menu::open_passive(app, captured).map(|()| Popup::Menu)
        } else {
            show(app, captured).map(Popup::Icon)
        };
        popup = shown.ok().map(|p| (p, Instant::now() + LIFETIME));
    }
    if let Some((shown, _)) = popup {
        shown.hide(app);
    }
}

fn show(app: &AppHandle, captured: Captured) -> Result<Bounds, String> {
    let w = app
        .get_webview_window(CHIP_LABEL)
        .ok_or("selection icon window missing")?;
    let (size, position) = assistant::placement(app, captured.anchor, CHIP_SIZE, CHIP_OFFSET)?;
    w.set_size(size).map_err(|e| e.to_string())?;
    w.set_position(position).map_err(|e| e.to_string())?;
    *app.state::<AutoSelectState>().captured.lock().unwrap() = Some(captured);
    let _ = app.emit_to(CHIP_LABEL, "selection-chip-shown", ());
    w.show().map_err(|e| e.to_string())?;
    Ok(Bounds::new(position, size))
}

/// Hide the icon and forget its text. Safe to call when already hidden.
pub fn hide(app: &AppHandle) {
    app.state::<AutoSelectState>().captured.lock().unwrap().take();
    if let Some(w) = app.get_webview_window(CHIP_LABEL) {
        let _ = w.hide();
    }
}

/// Clicking the icon hides it from outside the watcher, so check.
fn is_shown(app: &AppHandle) -> bool {
    app.get_webview_window(CHIP_LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

/// The icon was clicked: swap it for the menu.
#[tauri::command]
pub fn open_selection_chip(app: AppHandle) {
    let captured = app
        .state::<AutoSelectState>()
        .captured
        .lock()
        .unwrap()
        .take();
    if let Some(captured) = captured {
        selection_menu::open(&app, captured);
    }
    hide(&app);
}

/// Whether this build can watch for selections, so Settings can leave the
/// switch out where it could never work.
#[tauri::command]
pub fn auto_select_supported() -> bool {
    cfg!(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(g: &mut Gestures, at: Point, now: Instant) -> Option<Gesture> {
        g.down(at, now);
        g.up(at)
    }

    #[test]
    fn a_drag_is_a_gesture_and_a_shaky_click_is_not() {
        let mut g = Gestures::default();
        g.down((100, 100), Instant::now());
        assert_eq!(g.up((103, 102)), None);
        let mut g = Gestures::default();
        g.down((100, 100), Instant::now());
        assert_eq!(g.up((40, 100)), Some(Gesture { from: (100, 100), to: (40, 100) }));
    }

    #[test]
    fn double_and_triple_clicks_count_but_slow_or_distant_ones_do_not() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut g = Gestures::default();
        assert!(click(&mut g, (10, 10), t).is_none());
        assert!(click(&mut g, (11, 10), t + ms(200)).is_some());
        assert!(click(&mut g, (11, 10), t + ms(400)).is_some());
        assert!(click(&mut g, (11, 10), t + ms(1500)).is_none(), "too slow");
        assert!(click(&mut g, (60, 10), t + ms(1600)).is_none(), "somewhere else");
    }

    #[test]
    fn an_up_without_a_down_is_ignored() {
        let mut g = Gestures::default();
        assert_eq!(g.up((500, 500)), None);
        g.down((10, 10), Instant::now());
        g.reset();
        assert_eq!(g.up((500, 500)), None);
    }

    #[test]
    fn a_press_counts_as_on_a_window_only_inside_it() {
        // On a monitor left of the primary one, where x is negative.
        let chip = Bounds { position: (-500, 40), size: (54, 54) };
        assert!(chip.contains((-500, 40)));
        assert!(chip.contains((-447, 93)));
        assert!(!chip.contains((-446, 60)));
        assert!(!chip.contains((-501, 60)));
        assert!(!chip.contains((0, 0)));
    }

    const LINE: Rect = Rect { x: 100.0, y: 200.0, w: 300.0, h: 20.0 };

    #[test]
    fn a_drag_that_touches_the_text_made_the_selection() {
        // Usually one end is on the text; the other often overshoots.
        assert!(made_selection(&Gesture { from: (120, 210), to: (900, 214) }, &[LINE]));
        assert!(made_selection(&Gesture { from: (20, 500), to: (395, 215) }, &[LINE]));
    }

    #[test]
    fn dragging_a_scrollbar_or_title_bar_past_old_selected_text_does_not() {
        assert!(!made_selection(&Gesture { from: (1900, 100), to: (1900, 600) }, &[LINE]));
        assert!(!made_selection(&Gesture { from: (200, 10), to: (600, 90) }, &[LINE]));
    }

    #[test]
    fn an_app_that_reports_no_text_positions_is_trusted() {
        assert!(made_selection(&Gesture { from: (0, 0), to: (9, 9) }, &[]));
    }

    #[test]
    fn automatic_mode_is_opt_in_for_new_and_existing_settings() {
        assert!(!config::Settings::default().selection_menu.auto_show);
        let json = serde_json::json!({ "selectionMenu": { "shortcut": "Ctrl+Shift+Y" } });
        let s: config::Settings = serde_json::from_value(json).unwrap();
        assert!(!s.selection_menu.auto_show);
    }
}
