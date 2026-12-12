fn main() {
    let source = std::path::Path::new("../../src-tauri/src/transcription_coordinator.rs");
    println!("cargo:rerun-if-changed={}", source.display());
    let text = std::fs::read_to_string(source).unwrap();
    let first = text.find("enum PttAction").unwrap();
    let start = text[..first].rfind("#[derive").unwrap();
    let end = text.find("/// Serialises all transcription lifecycle").unwrap();
    let tests = text.find("#[cfg(test)]\nmod tests").unwrap();
    let binding = text.find("pub fn is_transcribe_binding").unwrap();
    let binding_end = binding + text[binding..].find("\n}").unwrap() + 2;
    let header = r#"
use std::time::{Duration, Instant};
use log::{debug, warn};
const DEBOUNCE: Duration = Duration::from_millis(30);
const RELEASE_GRACE: Duration = Duration::from_millis(50);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShortcutActivation { Toggle, PushToTalk, HoldOrToggle }
"#;
    let generated = format!("{header}\n{}\n{}\n{}", &text[start..end], &text[binding..binding_end], &text[tests..]);
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("coordinator.rs"), generated).unwrap();
}
