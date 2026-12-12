#[cfg(target_os = "windows")]
pub mod native;
use crate::notices::{self, Notice, NoticeCode, NoticeSource};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::{AppHandle, Manager};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static CANCEL_GENERATION: AtomicU64 = AtomicU64::new(0);
pub fn cancel() {
    CANCEL_GENERATION.fetch_add(1, Ordering::SeqCst);
}
pub fn is_active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}
pub fn foreground() -> usize {
    #[cfg(target_os = "windows")]
    {
        native::foreground()
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
    }
}

struct Finish(AppHandle);
impl Drop for Finish {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::SeqCst);
        crate::shortcut::unregister_cancel_shortcut(&self.0);
        crate::tray::set_tray_state(&self.0, crate::tray::TrayIconState::Idle);
        if let Some(coordinator) = self.0.try_state::<crate::TranscriptionCoordinator>() {
            coordinator.notify_processing_finished();
        }
    }
}

pub fn start(app: &AppHandle, foreground: usize) {
    let generation = CANCEL_GENERATION.load(Ordering::SeqCst);
    ACTIVE.store(true, Ordering::SeqCst);
    crate::shortcut::register_cancel_shortcut(app);
    crate::tray::set_tray_state(app, crate::tray::TrayIconState::Transcribing);
    crate::utils::show_processing_overlay(app);
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _finish = Finish(app.clone());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_with_generation(&app, foreground, generation)
        }))
        .unwrap_or_else(|_| Err("Selected-text formatting failed; nothing was replaced".into()));
        match result {
            Ok(()) => {
                notices::clear(&app, NoticeSource::Dictation);
                crate::utils::hide_recording_overlay(&app);
            }
            Err(error) => {
                log::warn!("Selected-text formatting failed: {error}");
                notices::raise(
                    &app,
                    Notice::new(NoticeCode::SelectionFormatFailed, NoticeSource::Dictation)
                        .with_detail(error),
                );
            }
        }
    });
}

pub fn run(app: &AppHandle, foreground: usize) -> Result<(), String> {
    run_with_generation(app, foreground, CANCEL_GENERATION.load(Ordering::SeqCst))
}

fn run_with_generation(app: &AppHandle, foreground: usize, generation: u64) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, foreground, generation);
        Err("Selected-text formatting in this build requires Windows".into())
    }
    #[cfg(target_os = "windows")]
    {
        if CANCEL_GENERATION.load(Ordering::SeqCst) != generation {
            return Ok(());
        }
        // Capture after the hotkey is released. Some accessibility providers
        // update their focused range while Ctrl/Shift are still held.
        native::wait_for_modifiers()?;
        let selection = native::Selection::capture(foreground)?;
        log::info!(
            "Selected-text formatting started ({} characters)",
            selection.text.chars().count()
        );
        native::wait_for_modifiers()?;
        selection.verify()?;
        let processed = tauri::async_runtime::block_on(crate::actions::complete_unless_cancelled(
            crate::actions::process_transcription_output(app, &selection.text, true),
            || CANCEL_GENERATION.load(Ordering::SeqCst) != generation,
        ));
        let Some(processed) = processed else {
            return Ok(());
        };
        if processed.post_process_failed {
            return Err(processed.post_process_error.unwrap_or_else(|| {
                "Formatting failed; the selected text was left unchanged".into()
            }));
        }
        if processed.final_text == selection.text {
            return Ok(());
        }
        native::wait_for_modifiers()?;
        crate::clipboard::replace_selected(processed.final_text, app.clone(), || {
            if CANCEL_GENERATION.load(Ordering::SeqCst) != generation {
                return Err("Formatting was cancelled".into());
            }
            selection.verify()
        })
    }
}
