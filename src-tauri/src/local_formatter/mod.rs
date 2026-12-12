mod engine;
pub mod models;
mod profiles;
pub mod terms;
mod validation;
use engine::Formatter;
use std::sync::{Mutex, OnceLock};

pub const TIMEOUT_MS: u32 = 60_000;

pub const PROVIDER_ID: &str = "local_formatter";
pub const MODEL: &str = "qwen3-0.6b-cleanup-q8_0.gguf";
pub const PROMPT_ID: &str = "local_format_dictation";
pub const INSTRUCTION: &str = "Edit this dictation into clean text. Preserve names, numbers, negations, facts and meaning. Remove filler words and repetitions. Correct punctuation and capitalization. Add paragraphs at topic changes. Format clearly enumerated items as numbered lists and unordered lists as bullets. Convert spoken formatting commands into formatting. Do not add information, answer questions or explain your edits. Return only the edited text.";

pub fn uses_training_prompt(filename: &str) -> bool {
    profiles::Profile::for_model(filename) != profiles::Profile::Standard
}

pub async fn format(
    filename: String,
    instruction: String,
    transcript: String,
    custom_words: Vec<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        static ENGINE: OnceLock<Mutex<Option<(std::path::PathBuf, Formatter)>>> = OnceLock::new();
        let mut slot = ENGINE
            .get_or_init(|| Mutex::new(None))
            .lock()
            .map_err(|_| "Local formatter lock was poisoned")?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let root = exe
            .parent()
            .ok_or("Could not locate Handy's portable folder")?;
        let model = models::resolve(&root.join("Data/text-models"), &filename)?;
        if slot.as_ref().map(|(path, _)| path) != Some(&model) {
            // Drop the previous model before loading its replacement: only one
            // formatter occupies memory, and a failed switch cannot use stale weights.
            *slot = None;
            #[cfg(target_os = "windows")]
            let library = root.join("resources/formatter/handy_formatter.dll");
            #[cfg(not(target_os = "windows"))]
            let library = root.join("resources/formatter/libhandy_formatter.so");
            *slot = Some((model.clone(), Formatter::load(&library, &model)?));
        }
        let started = std::time::Instant::now();
        let model_input = terms::normalize_site_codes(&transcript, &custom_words)?;
        let formatter = &mut slot.as_mut().ok_or("Local formatter was not loaded")?.1;
        let profile = profiles::Profile::for_model(&filename);
        let output = match profile.prompt(&model_input) {
            Some(prompt) => formatter.format_prompt(&prompt, TIMEOUT_MS),
            None => formatter.format(&instruction, &model_input, TIMEOUT_MS),
        }
        .map_err(|error| format!("{error} (model: {filename}; limit: {} seconds)", TIMEOUT_MS / 1000))?;
        let output = terms::normalize_site_codes(&output, &custom_words)?;
        let output = validation::validate(&transcript, &output)?;
        log::info!("Local formatting finished: model={}, input_chars={}, output_chars={}, elapsed_ms={}, changed={}",
            filename, transcript.chars().count(), output.chars().count(), started.elapsed().as_millis(), output != transcript);
        Ok(output)
    })
    .await
    .map_err(|e| format!("Local formatter task failed: {e}"))?
}
