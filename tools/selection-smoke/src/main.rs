#[path = "../../../src-tauri/src/selected_text/native.rs"]
pub mod native;
mod selected_text {
    pub use crate::native;
}
#[path = "../../../src-tauri/src/foreground_context.rs"]
mod foreground_context;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

fn pump() {
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
fn set_text(edit: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        SetWindowTextW(edit, PCWSTR(wide.as_ptr())).unwrap();
    }
}
fn select(edit: HWND, start: usize, end: usize) {
    unsafe {
        SendMessageW(
            edit,
            0x00B1,
            Some(WPARAM(start)),
            Some(LPARAM(end as isize)),
        );
    }
}
fn text(edit: HWND) -> String {
    let mut buffer = vec![0u16; 32769];
    let size = unsafe { GetWindowTextW(edit, &mut buffer) };
    String::from_utf16(&buffer[..size as usize]).unwrap()
}
fn run(exe: &Path, log: &Path, change: impl FnOnce(), should_change: bool) -> bool {
    let output = std::fs::File::create(log).unwrap();
    let mut child = Command::new(exe)
        .args(["--format-selection", "--json"])
        .env("HANDY_DISABLE_UPDATER", "1")
        .stdout(Stdio::from(output.try_clone().unwrap()))
        .stderr(Stdio::from(output))
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(45);
    let mut change = Some(change);
    loop {
        pump();
        if should_change
            && change.is_some()
            && std::fs::read_to_string(log)
                .unwrap_or_default()
                .contains("Selected-text formatting started")
        {
            change.take().unwrap()();
        }
        if let Some(status) = child.try_wait().unwrap() {
            assert!(
                !should_change || change.is_none(),
                "Capture marker missing: {}",
                std::fs::read_to_string(log).unwrap_or_default()
            );
            return status.success();
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            panic!("Selection CLI timed out");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

// Run UI Automation on its own apartment while pumping the fixture window.
fn read_hints(before_stop: impl FnOnce()) -> Option<Vec<String>> {
    let capture = foreground_context::capture(true, || {})?;
    let deadline = Instant::now() + Duration::from_millis(300);
    while Instant::now() < deadline {
        pump();
        std::thread::sleep(Duration::from_millis(2));
    }
    before_stop();
    let rx = capture.stop()?;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        pump();
        match rx.try_recv() {
            Ok(hints) => return Some(hints),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            Err(_) => std::thread::sleep(Duration::from_millis(2)),
        }
    }
    None
}

fn main() {
    let executable =
        std::path::PathBuf::from(std::env::args().nth(1).expect("path to staged handy.exe"));
    let root = executable.parent().unwrap();
    unsafe {
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Handy selected-text fixture"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            50,
            50,
            700,
            400,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(0x0004),
            10,
            10,
            650,
            200,
            Some(window),
            None,
            None,
            None,
        )
        .unwrap();
        let other = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!("Other field"),
            WS_CHILD | WS_VISIBLE,
            10,
            230,
            650,
            50,
            Some(window),
            None,
            None,
            None,
        )
        .unwrap();
        let _ = SetForegroundWindow(window);
        let _ = SetFocus(Some(edit));
        pump();
        assert_eq!(native::foreground(), window.0 as usize);
        native::wait_for_modifiers().unwrap();
        if std::env::args().nth(2).as_deref() == Some("--context") {
            let clipboard = GetClipboardSequenceNumber();
            set_text(edit, "ask Meredith about Acme Holdings");
            select(edit, 12, 12);
            let hints =
                read_hints(|| {}).expect("This EDIT control did not expose an editable caret");
            assert_eq!(
                foreground_context::correct("Meredyth", &hints, &[]),
                "Meredith"
            );
            assert!(hints.iter().any(|s| s == "Acme Holdings"));
            assert!(read_hints(|| {
                let _ = SetFocus(Some(other));
            })
            .is_none());
            let _ = SetFocus(Some(edit));
            set_text(
                edit,
                &format!("ask Meredith {} ask Tallulah", "a ".repeat(150)),
            );
            select(edit, 12, 12);
            assert_eq!(read_hints(|| {}).unwrap(), ["Meredith"]);
            println!("PASS: changed field discarded and 250-character limit respected");
            select(edit, 4, 12);
            assert!(read_hints(|| {}).is_none());
            select(edit, 12, 12);
            let style = GetWindowLongPtrW(edit, GWL_STYLE);
            for flag in [0x800, 0x20] {
                SetWindowLongPtrW(edit, GWL_STYLE, style | flag);
                assert!(read_hints(|| {}).is_none());
            }
            SetWindowLongPtrW(edit, GWL_STYLE, style);
            assert_eq!(GetClipboardSequenceNumber(), clipboard);
            println!("PASS: read-only and password controls skipped");
            println!("PASS: caret context on both sides, selection skipped, clipboard unchanged");
            let _ = DestroyWindow(window);
            return;
        }
        set_text(
            edit,
            "BEFORE|I will review the document tomorrow and get back to you|AFTER",
        );
        select(edit, 7, text(edit).encode_utf16().count() - 6);
        let snapshot = native::Selection::capture(window.0 as usize).unwrap();
        assert_eq!(
            snapshot.text,
            "I will review the document tomorrow and get back to you"
        );
        snapshot.verify().unwrap();
        let clipboard = GetClipboardSequenceNumber();
        assert!(run(
            &executable,
            &root.join("selection-replacement.log"),
            || {},
            false
        ));
        assert_eq!(
            text(edit),
            "BEFORE|I will review the document tomorrow and get back to you.|AFTER"
        );
        assert_eq!(
            GetClipboardSequenceNumber(),
            clipboard,
            "Direct replacement changed the clipboard"
        );
        println!("PASS: exact selected range replaced, no trailing space/auto-submit, clipboard unchanged");

        if std::env::args().any(|arg| arg == "--representative") {
            let raw = "At Dan 07, I need you to please double check something. Colon, new line. Can you check whether there's a flat fee amount in the amount of $265? New line, colon. Can you check if there's a billing invoice? New line, bullet. Can you check whether I ran a, sorry, whether I fixed the typo?";
            set_text(edit, raw);
            select(edit, 0, raw.encode_utf16().count());
            assert!(run(
                &executable,
                &root.join("selection-representative.log"),
                || {},
                false
            ));
            let cleaned = text(edit);
            assert!(
                cleaned.contains("DAN07") && cleaned.contains("$265"),
                "{cleaned}"
            );
            for phrase in ["flat fee", "billing invoice", "fixed the typo"] {
                assert!(cleaned.contains(phrase), "{cleaned}");
            }
            assert!(cleaned.to_lowercase().matches("can you check").count() >= 3);
            assert_eq!(GetClipboardSequenceNumber(), clipboard);
            println!(
                "PASS: representative selected text keeps all three questions, $265 and DAN07"
            );
        }

        let raw = "hi Sophie um thanks for your note new paragraph I have three questions first can you send the revised agreement second what is the deadline for comments third who is signing for Acme regards David";
        for (name, focus_change) in [("changed-selection", false), ("changed-focus", true)] {
            let _ = SetFocus(Some(edit));
            set_text(edit, raw);
            select(edit, 0, raw.encode_utf16().count());
            let ok = run(
                &executable,
                &root.join(format!("selection-{name}.log")),
                || {
                    if focus_change {
                        let _ = SetFocus(Some(other));
                    } else {
                        select(edit, 0, 0);
                    }
                },
                true,
            );
            assert!(!ok);
            assert_eq!(text(edit), raw);
            assert_eq!(text(other), "Other field");
            println!("PASS: {name} leaves both fields unchanged");
        }
        let _ = SetFocus(Some(edit));
        select(edit, 0, 0);
        assert!(!run(
            &executable,
            &root.join("selection-empty.log"),
            || {},
            false
        ));
        assert_eq!(text(edit), raw);
        println!("PASS: empty selection is not replaced or copied from clipboard");
        let style = GetWindowLongPtrW(edit, GWL_STYLE);
        SetWindowLongPtrW(edit, GWL_STYLE, style | 0x800);
        select(edit, 0, 4);
        assert!(native::Selection::capture(window.0 as usize).is_err());
        SetWindowLongPtrW(edit, GWL_STYLE, style | 0x20);
        assert!(native::Selection::capture(window.0 as usize).is_err());
        println!("PASS: read-only and password controls are rejected");
        SetWindowLongPtrW(edit, GWL_STYLE, style);
        set_text(edit, "a😀b");
        select(edit, 1, 3);
        assert_eq!(
            native::Selection::capture(window.0 as usize).unwrap().text,
            "😀"
        );
        println!("PASS: UTF-16 selection boundaries preserve emoji");
        let _ = DestroyWindow(window);
    }
}
