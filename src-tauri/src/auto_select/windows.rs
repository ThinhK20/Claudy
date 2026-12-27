//! The two Windows pieces of automatic mode: a low-level mouse hook that says
//! when a selection may have been made, and a UI Automation client that reads
//! it without touching the keyboard or the clipboard.

use std::cell::RefCell;
use std::sync::mpsc::{channel, Sender};

use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, SAFEARRAY,
};
use windows::Win32::System::Ole::{
    SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
    SafeArrayUnaccessData,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, UIA_TextPatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, PeekMessageW,
    PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, MSG, MSLLHOOKSTRUCT,
    PM_NOREMOVE, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEHWHEEL,
    WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN,
};

use super::{made_selection, Gesture, Input, Rect};
use crate::selection_menu::MAX_SELECTION_CHARS;

thread_local! {
    /// Windows calls the hook on the thread that installed it, so the sender
    /// can live there instead of in a global.
    static SENDER: RefCell<Option<Sender<Input>>> = const { RefCell::new(None) };
}

/// Runs for every mouse event in the system, and the pointer waits for it: do
/// nothing here but pass on the few that matter.
unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION on WH_MOUSE_LL, lparam is a MSLLHOOKSTRUCT.
        let pt = unsafe { (*(lparam.0 as *const MSLLHOOKSTRUCT)).pt };
        let input = match wparam.0 as u32 {
            WM_LBUTTONDOWN => Some(Input::Down((pt.x, pt.y))),
            WM_LBUTTONUP => Some(Input::Up((pt.x, pt.y))),
            WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                Some(Input::Other((pt.x, pt.y)))
            }
            _ => None,
        };
        if let Some(input) = input {
            SENDER.with_borrow(|tx| {
                if let Some(tx) = tx {
                    let _ = tx.send(input);
                }
            });
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// The installed mouse hook. Dropping it removes the hook and closes the
/// channel.
pub struct Hook {
    thread_id: u32,
}

impl Hook {
    pub fn install(tx: Sender<Input>) -> Result<Self, String> {
        let (ready_tx, ready) = channel();
        // Its own thread: a low-level hook needs a message loop, and sharing
        // the UI's would make the pointer lag whenever the UI is busy.
        std::thread::Builder::new()
            .name("mouse-hook".into())
            .spawn(move || unsafe {
                let mut msg = MSG::default();
                // Creates this thread's queue, so a quit posted right after
                // `install` returns can't be lost.
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                SENDER.set(Some(tx));
                let hook = match SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), None, 0) {
                    Ok(hook) => hook,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("couldn't watch the mouse: {e}")));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(GetCurrentThreadId()));
                // 0 = WM_QUIT, -1 = error; both end it.
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
                let _ = UnhookWindowsHookEx(hook);
                SENDER.set(None);
            })
            .map_err(|e| e.to_string())?;
        let thread_id = ready.recv().map_err(|e| e.to_string())??;
        Ok(Self { thread_id })
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

/// How long an app may take to answer. A hung app must not hang the watcher.
const UIA_TIMEOUT_MS: u32 = 500;
/// The text usually belongs to the focused element or something just above it.
const MAX_PARENTS: usize = 8;

/// Reads selections. Tied to the thread that created it.
pub struct Reader {
    /// `None` only while dropping: it must go before `CoUninitialize`.
    automation: Option<IUIAutomation2>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.automation = None;
        unsafe { CoUninitialize() };
    }
}

enum Found {
    Text(String),
    /// Nothing here, but another element may have it.
    Nothing,
    /// A password box: stop looking.
    Private,
}

impl Reader {
    pub fn new() -> Result<Self, String> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
            // From here on `Drop` balances CoInitializeEx, on errors too.
            let mut reader = Self { automation: None };
            let automation: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("UI Automation is unavailable: {e}"))?;
            let _ = automation.SetConnectionTimeout(UIA_TIMEOUT_MS);
            let _ = automation.SetTransactionTimeout(UIA_TIMEOUT_MS);
            reader.automation = Some(automation);
            Ok(reader)
        }
    }

    /// The text this gesture selected, or `None` if it didn't select any, the
    /// app doesn't expose it, or it is Claudy's own window.
    pub fn read(&self, gesture: &Gesture) -> Option<String> {
        if foreground_is_own() {
            return None;
        }
        self.read_from_screen(gesture)
    }

    fn read_from_screen(&self, gesture: &Gesture) -> Option<String> {
        let automation = self.automation.as_ref()?;
        let point = POINT { x: gesture.to.0, y: gesture.to.1 };
        // Focus first: a drag often ends outside the element it started in.
        let candidates = [
            unsafe { automation.GetFocusedElement() },
            unsafe { automation.ElementFromPoint(point) },
        ];
        for element in candidates.into_iter().flatten() {
            match self.selection_of(element, gesture) {
                Found::Text(text) => return Some(text),
                Found::Private => return None,
                Found::Nothing => {}
            }
        }
        None
    }

    /// Look for selected text on `element`, then on its ancestors.
    fn selection_of(&self, element: IUIAutomationElement, gesture: &Gesture) -> Found {
        let Some(automation) = self.automation.as_ref() else {
            return Found::Nothing;
        };
        unsafe {
            if element.CurrentIsPassword().is_ok_and(|b| b.as_bool()) {
                return Found::Private;
            }
            let walker = automation.ControlViewWalker();
            let mut element = element;
            for _ in 0..=MAX_PARENTS {
                let pattern =
                    element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId);
                if let Ok(pattern) = pattern {
                    if let Some((text, lines)) = selected_text(&pattern) {
                        return if made_selection(gesture, &lines) {
                            Found::Text(text)
                        } else {
                            Found::Nothing
                        };
                    }
                }
                let Ok(parent) = walker.as_ref().map_err(|_| ()).and_then(|w| {
                    w.GetParentElement(&element).map_err(|_| ())
                }) else {
                    break;
                };
                element = parent;
            }
        }
        Found::Nothing
    }
}

/// The selected text and where its lines are, or `None` when it is blank.
unsafe fn selected_text(pattern: &IUIAutomationTextPattern) -> Option<(String, Vec<Rect>)> {
    unsafe {
        let ranges = pattern.GetSelection().ok()?;
        let mut text = String::new();
        let mut lines = Vec::new();
        for i in 0..ranges.Length().ok()? {
            let Ok(range) = ranges.GetElement(i) else { continue };
            // One over the limit is enough for the menu to say "too long".
            if let Ok(part) = range.GetText(MAX_SELECTION_CHARS as i32 + 1) {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&part.to_string());
            }
            lines.extend(line_rects(&range));
        }
        (!text.trim().is_empty()).then_some((text, lines))
    }
}

/// A flat array of x, y, width, height per visible line.
unsafe fn line_rects(range: &IUIAutomationTextRange) -> Vec<Rect> {
    unsafe {
        let Ok(array) = range.GetBoundingRectangles() else {
            return Vec::new();
        };
        if array.is_null() {
            return Vec::new();
        }
        let numbers = read_f64s(array).unwrap_or_default();
        let _ = SafeArrayDestroy(array);
        let (lines, _) = numbers.as_chunks::<4>();
        lines
            .iter()
            .map(|&[x, y, w, h]| Rect { x, y, w, h })
            .collect()
    }
}

unsafe fn read_f64s(array: *const SAFEARRAY) -> windows::core::Result<Vec<f64>> {
    unsafe {
        let len = SafeArrayGetUBound(array, 1)? - SafeArrayGetLBound(array, 1)? + 1;
        if len <= 0 {
            return Ok(Vec::new());
        }
        let mut data = std::ptr::null_mut();
        SafeArrayAccessData(array, &mut data)?;
        let numbers = std::slice::from_raw_parts(data as *const f64, len as usize).to_vec();
        SafeArrayUnaccessData(array)?;
        Ok(numbers)
    }
}

fn foreground_is_own() -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == std::process::id()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auto_select::Gestures;
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, SetFocus, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN,
        MOUSEEVENTF_LEFTUP, MOUSEINPUT, MOUSE_EVENT_FLAGS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, GetWindowRect, SendMessageW,
        SetCursorPos, SetForegroundWindow, TranslateMessage, WINDOW_STYLE, WS_EX_TOPMOST,
        WS_POPUP, WS_VISIBLE,
    };

    const EM_SETSEL: u32 = 0x00B1;
    const ES_PASSWORD: u32 = 0x0020;

    /// One text box at a time: they share the screen and the focus.
    static DESKTOP: Mutex<()> = Mutex::new(());

    /// A standard text box on its own UI thread, as it would be in any app.
    struct TextBox {
        _desktop: MutexGuard<'static, ()>,
        hwnd: isize,
        thread_id: u32,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl TextBox {
        fn open(text: PCWSTR, extra_style: u32) -> Self {
            // A failed test poisons the lock; the others should still run.
            let desktop = DESKTOP.lock().unwrap_or_else(|e| e.into_inner());
            let text = text.0 as usize; // a 'static literal
            let (tx, rx) = channel();
            let thread = std::thread::spawn(move || unsafe {
                let hwnd = CreateWindowExW(
                    WS_EX_TOPMOST,
                    w!("EDIT"),
                    PCWSTR(text as *const u16),
                    WS_POPUP | WS_VISIBLE | WINDOW_STYLE(extra_style),
                    200,
                    200,
                    400,
                    40,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
                let _ = SetForegroundWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
                tx.send((hwnd.0 as isize, GetCurrentThreadId())).unwrap();
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let _ = DestroyWindow(hwnd);
            });
            let (hwnd, thread_id) = rx.recv().unwrap();
            Self { _desktop: desktop, hwnd, thread_id, thread: Some(thread) }
        }

        fn hwnd(&self) -> HWND {
            HWND(self.hwnd as *mut _)
        }

        fn select(&self, from: usize, to: isize) {
            unsafe { SendMessageW(self.hwnd(), EM_SETSEL, Some(WPARAM(from)), Some(LPARAM(to))) };
        }

        fn found(&self, reader: &Reader, gesture: &Gesture) -> Found {
            let automation = reader.automation.as_ref().unwrap();
            // UI Automation can answer E_FAIL for a window that has only just
            // opened, so give it a moment. The app itself reads long-lived
            // windows, and treats an error as "no selection".
            let deadline = Instant::now() + Duration::from_secs(5);
            let element = loop {
                match unsafe { automation.ElementFromHandle(self.hwnd()) } {
                    Ok(element) => break element,
                    Err(e) if Instant::now() > deadline => panic!("no element: {e}"),
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            };
            reader.selection_of(element, gesture)
        }
    }

    impl Drop for TextBox {
        fn drop(&mut self) {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
            let _ = self.thread.take().unwrap().join();
        }
    }

    const ON_TEXT: Gesture = Gesture { from: (205, 205), to: (240, 210) };

    #[test]
    fn reads_what_is_selected_in_a_standard_text_box() {
        let reader = Reader::new().unwrap();
        let text_box = TextBox::open(w!("Xin chào brave world"), 0);
        text_box.select(4, 8);
        match text_box.found(&reader, &ON_TEXT) {
            Found::Text(text) => assert_eq!(text, "chào"),
            _ => panic!("no selection found"),
        }
        // The same selection, but the mouse was busy somewhere else.
        let elsewhere = Gesture { from: (900, 20), to: (900, 700) };
        assert!(matches!(text_box.found(&reader, &elsewhere), Found::Nothing));
        // Just a caret.
        text_box.select(4, 4);
        assert!(matches!(text_box.found(&reader, &ON_TEXT), Found::Nothing));
    }

    #[test]
    fn never_reads_a_password_box() {
        let reader = Reader::new().unwrap();
        let text_box = TextBox::open(w!("hunter2"), ES_PASSWORD);
        text_box.select(0, -1);
        assert!(matches!(text_box.found(&reader, &ON_TEXT), Found::Private));
    }

    #[test]
    fn dropping_the_hook_closes_the_channel() {
        let (tx, rx) = channel();
        drop(Hook::install(tx).unwrap());
        let deadline = Instant::now() + Duration::from_secs(5);
        // Real mouse events may still arrive first on a developer's machine.
        loop {
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(_) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(e) => panic!("the hook thread is still running: {e}"),
            }
        }
    }

    /// End to end with a real mouse: hook, gesture rules, then the read.
    #[test]
    #[ignore = "takes over the mouse; CI runs it on Windows"]
    fn desktop_double_click_selects_and_reads_a_word() {
        fn button(flags: MOUSE_EVENT_FLAGS) {
            let input = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } },
            };
            let sent = unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
            assert_eq!(sent, 1, "the desktop refused simulated input");
        }

        let reader = Reader::new().unwrap();
        let text_box = TextBox::open(w!("Wonderful things"), 0);
        std::thread::sleep(Duration::from_millis(500));
        let (tx, rx) = channel();
        let _hook = Hook::install(tx).unwrap();
        let mut rect = RECT::default();
        unsafe {
            GetWindowRect(text_box.hwnd(), &mut rect).unwrap();
            SetCursorPos(rect.left + 20, rect.top + 8).unwrap();
        }
        for _ in 0..2 {
            button(MOUSEEVENTF_LEFTDOWN);
            button(MOUSEEVENTF_LEFTUP);
            std::thread::sleep(Duration::from_millis(60));
        }

        let mut gestures = Gestures::default();
        let mut gesture = None;
        while gesture.is_none() {
            match rx.recv_timeout(Duration::from_secs(5)).expect("no mouse events") {
                Input::Down(p) => gestures.down(p, Instant::now()),
                Input::Up(p) => gesture = gestures.up(p),
                Input::Other(_) => {}
            }
        }
        std::thread::sleep(Duration::from_millis(300));
        // `read` itself would refuse: the text box belongs to this process.
        let text = reader.read_from_screen(&gesture.unwrap());
        assert_eq!(text.as_deref().map(str::trim), Some("Wonderful"));
    }
}
