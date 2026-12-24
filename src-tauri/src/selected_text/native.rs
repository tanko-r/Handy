use std::marker::PhantomData;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Variant::{VariantClear, VariantToBoolean};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, TextPatternRangeEndpoint_End, TextPatternRangeEndpoint_Start,
    UIA_IsReadOnlyAttributeId, UIA_TextPatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

pub fn foreground() -> usize {
    unsafe { GetForegroundWindow().0 as usize }
}

pub fn wait_for_modifiers() -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(3);
    while unsafe {
        [VK_CONTROL, VK_MENU, VK_SHIFT]
            .iter()
            .any(|key| GetAsyncKeyState(key.0 as i32) < 0)
    } {
        if Instant::now() >= deadline {
            return Err("Release the shortcut keys and try again".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

/// Kept on one worker thread from capture through replacement. COM clients are
/// released before their apartment, and never cross an async/thread boundary.
struct AccessibleSelection {
    automation: IUIAutomation,
    focused: IUIAutomationElement,
    pattern: IUIAutomationTextPattern,
    range: IUIAutomationTextRange,
    foreground: usize,
    pub text: String,
    _thread: PhantomData<Rc<()>>,
    _com: Com,
}

impl AccessibleSelection {
    pub fn capture(expected_foreground: usize) -> Result<Self, String> {
        if expected_foreground == 0 || foreground() != expected_foreground {
            return Err("The active window changed; select the text and try again".into());
        }
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
            let apartment = Com;
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| e.to_string())?;
            let focused = automation.GetFocusedElement().map_err(|e| e.to_string())?;
            if focused
                .CurrentIsPassword()
                .map_err(|e| e.to_string())?
                .as_bool()
            {
                return Err("Password fields cannot be formatted".into());
            }
            let walker = automation.ControlViewWalker().map_err(|e| e.to_string())?;
            let mut element = focused.clone();
            let mut pattern = None;
            for _ in 0..4 {
                if let Ok(found) =
                    element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                {
                    pattern = Some(found);
                    break;
                }
                match walker.GetParentElement(&element) {
                    Ok(parent) => element = parent,
                    Err(_) => break,
                }
            }
            let pattern = pattern.ok_or(
                "This application does not expose a text selection to Windows accessibility",
            )?;
            let ranges = pattern.GetSelection().map_err(|e| e.to_string())?;
            if ranges.Length().map_err(|e| e.to_string())? != 1 {
                return Err("Select one continuous block of editable text".into());
            }
            let range = ranges
                .GetElement(0)
                .map_err(|e| e.to_string())?
                .Clone()
                .map_err(|e| e.to_string())?;
            require_editable(&range)?;
            let text = range.GetText(32769).map_err(|e| e.to_string())?.to_string();
            if text.trim().is_empty() {
                return Err("Select some text before pressing the formatting shortcut".into());
            }
            if text.chars().count() > 32768 {
                return Err("The selected text is too long".into());
            }
            Ok(Self {
                automation,
                focused,
                pattern,
                range,
                foreground: expected_foreground,
                text,
                _thread: PhantomData,
                _com: apartment,
            })
        }
    }

    pub fn verify(&self) -> Result<(), String> {
        let changed = "Focus or the selected text changed; nothing was replaced";
        if foreground() != self.foreground {
            return Err(changed.into());
        }
        unsafe {
            let focused = self.automation.GetFocusedElement().map_err(|_| changed)?;
            if !self
                .automation
                .CompareElements(&self.focused, &focused)
                .map_err(|_| changed)?
                .as_bool()
            {
                return Err(changed.into());
            }
            let ranges = self.pattern.GetSelection().map_err(|_| changed)?;
            if ranges.Length().map_err(|_| changed)? != 1 {
                return Err(changed.into());
            }
            let range = ranges.GetElement(0).map_err(|_| changed)?;
            require_editable(&range)?;
            for endpoint in [TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End] {
                if self
                    .range
                    .CompareEndpoints(endpoint, &range, endpoint)
                    .map_err(|_| changed)?
                    != 0
                {
                    return Err(changed.into());
                }
            }
            if range.GetText(32769).map_err(|_| changed)?.to_string() != self.text {
                return Err(changed.into());
            }
        }
        Ok(())
    }
}

unsafe fn require_editable(range: &IUIAutomationTextRange) -> Result<(), String> {
    let mut attribute = range
        .GetAttributeValue(UIA_IsReadOnlyAttributeId)
        .map_err(|e| e.to_string())?;
    let read_only = VariantToBoolean(&attribute);
    let _ = VariantClear(&mut attribute);
    match read_only {
        Ok(value) if !value.as_bool() => Ok(()),
        _ => Err("Select text in an editable field".into()),
    }
}

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetGUIThreadInfo, GetWindowLongPtrW, GetWindowThreadProcessId,
    SendMessageTimeoutW, GUITHREADINFO, GWL_STYLE, SMTO_ABORTIFHUNG, SMTO_BLOCK, WM_GETTEXT,
    WM_GETTEXTLENGTH,
};

struct ClassicSelection {
    foreground: usize,
    focus: usize,
    start: u32,
    end: u32,
    text: String,
}
impl ClassicSelection {
    fn focus() -> Result<HWND, String> {
        unsafe {
            let window = GetForegroundWindow();
            let thread = GetWindowThreadProcessId(window, None);
            let mut info = GUITHREADINFO {
                cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            GetGUIThreadInfo(thread, &mut info).map_err(|e| e.to_string())?;
            Ok(info.hwndFocus)
        }
    }
    fn message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Result<usize, String> {
        let mut result = 0;
        let sent = unsafe {
            SendMessageTimeoutW(
                window,
                message,
                w,
                l,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                500,
                Some(&mut result),
            )
        };
        if sent.0 == 0 {
            Err("The selected text control did not respond".into())
        } else {
            Ok(result)
        }
    }
    fn endpoints(focus: HWND) -> Result<(u32, u32), String> {
        let mut start = 0u32;
        let mut end = 0u32;
        // EM_GETSEL is a standard system-marshalled Edit message (below WM_USER).
        Self::message(
            focus,
            0x00B0,
            WPARAM((&mut start as *mut u32) as usize),
            LPARAM((&mut end as *mut u32) as isize),
        )?;
        Ok((start, end))
    }

    fn capture(expected: usize) -> Result<Option<Self>, String> {
        if foreground() != expected {
            return Err("The active window changed".into());
        }
        let focus = Self::focus()?;
        let mut class = [0u16; 128];
        let size = unsafe { GetClassNameW(focus, &mut class) };
        let name = String::from_utf16_lossy(&class[..size.max(0) as usize]).to_lowercase();
        if name != "edit" && !name.starts_with("richedit") {
            return Ok(None);
        }
        let style = unsafe { GetWindowLongPtrW(focus, GWL_STYLE) };
        if style & (0x20 | 0x800) != 0 {
            return Err("Password and read-only fields cannot be formatted".into());
        }
        let length = Self::message(focus, WM_GETTEXTLENGTH, WPARAM(0), LPARAM(0))?;
        if length > 32768 {
            return Ok(None);
        }
        let (start, end) = Self::endpoints(focus)?;
        if start == end {
            return Err("Select some text before pressing the formatting shortcut".into());
        }
        let mut buffer = vec![0u16; length + 1];
        let read = Self::message(
            focus,
            WM_GETTEXT,
            WPARAM(buffer.len()),
            LPARAM(buffer.as_mut_ptr() as isize),
        )?;
        if start > end || end as usize > read {
            return Err("The selection changed while it was being read".into());
        }
        let text =
            String::from_utf16(&buffer[start as usize..end as usize]).map_err(|e| e.to_string())?;
        if text.trim().is_empty() {
            return Err("Select some text before pressing the formatting shortcut".into());
        }
        Ok(Some(Self {
            foreground: expected,
            focus: focus.0 as usize,
            start,
            end,
            text,
        }))
    }
    fn verify(&self) -> Result<(), String> {
        let current = Self::capture(self.foreground)?.ok_or("The text control changed")?;
        if current.focus != self.focus
            || current.start != self.start
            || current.end != self.end
            || current.text != self.text
        {
            return Err("Focus or the selected text changed; nothing was replaced".into());
        }
        Ok(())
    }
}

enum Source {
    Classic(ClassicSelection),
    Accessible(AccessibleSelection),
}
pub struct Selection {
    source: Source,
    pub text: String,
}
impl Selection {
    pub fn capture(expected_foreground: usize) -> Result<Self, String> {
        if let Some(classic) = ClassicSelection::capture(expected_foreground)? {
            return Ok(Self {
                text: classic.text.clone(),
                source: Source::Classic(classic),
            });
        }
        let accessible = AccessibleSelection::capture(expected_foreground)?;
        Ok(Self {
            text: accessible.text.clone(),
            source: Source::Accessible(accessible),
        })
    }
    pub fn verify(&self) -> Result<(), String> {
        match &self.source {
            Source::Classic(s) => s.verify(),
            Source::Accessible(s) => s.verify(),
        }
    }
}

fn verify_edit(focus: HWND, expected: usize) -> Option<()> {
    let style = unsafe { GetWindowLongPtrW(focus, GWL_STYLE) };
    if style == 0 || style & (0x20 | 0x800) != 0 {
        return None;
    }
    // EM_GETPASSWORDCHAR also covers a mask set independently of ES_PASSWORD.
    let mask = ClassicSelection::message(focus, 0x00D2, WPARAM(0), LPARAM(0)).ok()?;
    (mask == 0 && foreground() == expected && ClassicSelection::focus().ok()? == focus)
        .then_some(())
}

// Standard Win32 EDIT controls may lack a UIA text provider. WM_GETTEXT
// starts at zero, so only use it when that prefix fits the caret budget.
fn edit_context(
    focus: HWND,
    expected: usize,
    caret: usize,
    stop: std::sync::mpsc::Receiver<()>,
    preview: impl FnOnce(),
) -> Option<Vec<String>> {
    let mut buffer = vec![0u16; caret + 250 + 1];
    let read = ClassicSelection::message(
        focus,
        WM_GETTEXT,
        WPARAM(buffer.len()),
        LPARAM(buffer.as_mut_ptr() as isize),
    )
    .ok()?;
    if read < caret || read >= buffer.len() {
        return None;
    }
    let hints = crate::foreground_context::extract(&String::from_utf16_lossy(&buffer[..read]));
    if !hints.is_empty() {
        preview();
    }
    stop.recv().ok()?;
    verify_edit(focus, expected)?;
    Some(hints)
}

/// Read only a collapsed caret in the focused editor. Never walk up to the
/// enclosing page, copy the selection, or read beyond the caret budget.
pub fn caret_context(
    expected: usize,
    stop: std::sync::mpsc::Receiver<()>,
    preview: impl FnOnce(),
) -> Option<Vec<String>> {
    use windows::Win32::UI::Accessibility::{
        TextUnit_Character, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
    };
    if foreground() != expected {
        return None;
    }
    if let Ok(focus) = ClassicSelection::focus() {
        let mut class = [0u16; 64];
        let size = unsafe { GetClassNameW(focus, &mut class) };
        if String::from_utf16_lossy(&class[..size.max(0) as usize]).eq_ignore_ascii_case("edit") {
            verify_edit(focus, expected)?;
            let (start, end) = ClassicSelection::endpoints(focus).ok()?;
            if start != end {
                return None;
            }
            if start <= 1000 {
                return edit_context(focus, expected, start as usize, stop, preview);
            }
        }
    }
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let _apartment = Com;
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let field = automation.GetFocusedElement().ok()?;
        let same_field = || -> Option<()> {
            let current = automation.GetFocusedElement().ok()?;
            (foreground() == expected
                && automation.CompareElements(&field, &current).ok()?.as_bool()
                && current.CurrentHasKeyboardFocus().ok()?.as_bool()
                && !current.CurrentIsPassword().ok()?.as_bool())
            .then_some(())
        };
        same_field()?;
        let kind = field.CurrentControlType().ok()?;
        if kind != UIA_EditControlTypeId && kind != UIA_DocumentControlTypeId {
            return None;
        }
        let pattern = field
            .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
            .ok()?;
        let ranges = pattern.GetSelection().ok()?;
        if ranges.Length().ok()? != 1 {
            return None;
        }
        let range = ranges.GetElement(0).ok()?.Clone().ok()?;
        let start = TextPatternRangeEndpoint_Start;
        let end = TextPatternRangeEndpoint_End;
        if range.CompareEndpoints(start, &range, end).ok()? != 0 {
            return None;
        }
        range
            .MoveEndpointByUnit(start, TextUnit_Character, -1000)
            .ok()?;
        range
            .MoveEndpointByUnit(end, TextUnit_Character, 250)
            .ok()?;
        require_editable(&range).ok()?;
        same_field()?;
        let hints = crate::foreground_context::extract(&range.GetText(1250).ok()?.to_string());
        if !hints.is_empty() {
            preview();
        }
        // The sender is dropped on cancellation. Keep COM objects on this
        // thread to verify the destination once more when dictation stops.
        stop.recv().ok()?;
        same_field()?;
        Some(hints)
    }
}
