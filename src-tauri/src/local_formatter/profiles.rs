/// Muesli v12/v15 training instruction. Sources and pinned revisions are in
/// LOCAL-FORMATTER.md. No screen context is collected or added.
pub const MUESLI_INSTRUCTION: &str = include_str!("muesli-instruction.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Standard,
    MuesliQwen,
    MuesliLfm3,
    Spokenly,
}
impl Profile {
    pub fn for_model(filename: &str) -> Self {
        let name = filename.to_ascii_lowercase();
        if name.starts_with("qwen35-0.8b-muesli-")
            && (name.contains("-v12-") || name.contains("-v15-"))
        {
            Self::MuesliQwen
        } else if name.starts_with("lfm3-1.7b-muesli-") && name.contains("-v15-") {
            Self::MuesliLfm3
        } else if name.starts_with("cleanup-1-") && name.ends_with(".gguf") {
            Self::Spokenly
        } else {
            Self::Standard
        }
    }
    pub fn prompt(self, transcript: &str) -> Option<String> {
        // Spokenly's cleanup-1 GGUF was trained for a plain text prompt with
        // no chat wrapper (see its README): exactly "text: <transcript>\nout:".
        if self == Self::Spokenly {
            return Some(format!("text: {transcript}\nout:"));
        }
        let body = format!("{MUESLI_INSTRUCTION}\n\n{transcript}");
        match self {
            Self::Standard => None,
            Self::MuesliQwen => Some(format!("<|im_start|>user\n{body}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n")),
            Self::MuesliLfm3 => Some(format!("<|startoftext|><|im_start|>user\n{body}<|im_end|>\n<|im_start|>assistant\n<think></think>")),
            Self::Spokenly => unreachable!(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_specific_prompts_match_publishers_wire_format() {
        let raw = "um no wait use 42";
        for (name, expected) in [
            ("qwen35-0.8b-muesli-v12-Q8_0.gguf", Profile::MuesliQwen),
            ("qwen35-0.8b-muesli-v15-Q8_0.gguf", Profile::MuesliQwen),
            ("lfm3-1.7b-muesli-v15-Q8_0.gguf", Profile::MuesliLfm3),
        ] {
            let profile = Profile::for_model(name);
            assert_eq!(profile, expected);
            let prompt = profile.prompt(raw).unwrap();
            assert!(prompt.contains(&format!("{MUESLI_INSTRUCTION}\n\n{raw}<|im_end|>")));
            assert_eq!(prompt.matches("<|im_start|>user").count(), 1);
            assert!(!prompt.contains("<|im_start|>system"));
            assert!(!prompt.contains("<APP-CONTEXT>\n"));
            if profile == Profile::MuesliLfm3 {
                assert!(prompt.starts_with("<|startoftext|>"));
                assert!(prompt.ends_with("<think></think>"));
            } else {
                assert!(prompt.ends_with("<think>\n\n</think>\n\n"));
            }
        }
        // Spokenly cleanup-1 uses the publisher's plain-text format.
        assert_eq!(
            Profile::for_model("cleanup-1-q8_0.gguf"),
            Profile::Spokenly
        );
        assert_eq!(
            Profile::for_model("cleanup-1-q4_0.gguf"),
            Profile::Spokenly
        );
        assert_eq!(
            Profile::Spokenly.prompt("um hi there"),
            Some("text: um hi there\nout:".to_string())
        );
        assert_eq!(
            Profile::for_model("qwen3-0.6b-cleanup-q8_0.gguf"),
            Profile::Standard
        );
        assert_eq!(Profile::for_model("random-qwen.gguf"), Profile::Standard);
    }
}
