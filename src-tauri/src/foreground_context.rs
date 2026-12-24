//! One optional, short-lived vocabulary per microphone recording.
use std::sync::mpsc::{Receiver, Sender};

#[derive(Debug)]
pub struct Capture {
    stop: Sender<()>,
    result: Receiver<Vec<String>>,
}

impl Capture {
    pub fn stop(self) -> Option<Receiver<Vec<String>>> {
        self.stop.send(()).ok()?;
        Some(self.result)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn capture(_: bool, _: impl FnOnce() + Send + 'static) -> Option<Capture> {
    None
}

#[cfg(target_os = "windows")]
pub fn capture(enabled: bool, preview: impl FnOnce() + Send + 'static) -> Option<Capture> {
    use crate::selected_text::native;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    };
    // A hung accessibility provider must not accumulate worker threads.
    static BUSY: AtomicBool = AtomicBool::new(false);
    if !enabled {
        return None;
    }
    let window = native::foreground();
    if window == 0 || BUSY.swap(true, Ordering::AcqRel) {
        return None;
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            BUSY.store(false, Ordering::Release);
        }
    }
    let guard = Guard;
    let (stop, stopped) = mpsc::channel();
    let (tx, result) = mpsc::channel();
    std::thread::Builder::new()
        .name("caret-context".into())
        .spawn(move || {
            let _guard = guard;
            if let Some(terms) = native::caret_context(window, stopped, preview) {
                let _ = tx.send(terms);
            }
        })
        .ok()?;
    Some(Capture { stop, result })
}

#[cfg(any(target_os = "windows", test))]
pub fn extract(text: &str) -> Vec<String> {
    let mut hints = Vec::new();
    let mut phrase = Vec::new();
    let mut seen_words = std::collections::HashSet::new();
    let mut sentence_start = true;
    // Reject entire non-word tokens (including addresses, URLs and IDs).
    for token in text.split_whitespace().chain([""]) {
        let word = token.trim_matches(|c: char| ".,!?;:()[]“”\"".contains(c));
        let len = word.chars().count();
        let simple = (3..=32).contains(&len)
            && word
                .split('-')
                .all(|part| !part.is_empty() && part.chars().all(char::is_alphabetic))
            && (!word.contains('-') || word.chars().filter(|c| c.is_uppercase()).count() >= 2);
        let distinctive = word.chars().skip(1).any(char::is_uppercase);
        let name = simple
            && word.starts_with(char::is_uppercase)
            && (!sentence_start || distinctive || len >= 6)
            && !matches!(
                word,
                "Compare"
                    | "Review"
                    | "Please"
                    | "Thanks"
                    | "Hello"
                    | "Regarding"
                    | "Subject"
                    | "Dear"
            );
        if name && distinctive && !phrase.is_empty() {
            hints.push(phrase.join(" "));
            phrase.clear();
        }
        if name {
            phrase.push(word);
        }
        if (!name || phrase.len() == 4 || token != word) && !phrase.is_empty() {
            hints.push(phrase.join(" "));
            phrase.clear();
        }
        if simple && len >= 8 && word.chars().all(char::is_lowercase) && !seen_words.insert(word) {
            hints.push(word.to_owned());
        }
        sentence_start = token.ends_with(['.', '!', '?']);
    }
    let mut seen = std::collections::HashSet::new();
    hints.reverse();
    hints.retain(|term| seen.insert(term.to_lowercase()));
    // Keep distinctive product names and acronyms ahead of ordinary signature words.
    hints.sort_by_key(|term| {
        !term
            .split_whitespace()
            .any(|part| part.chars().skip(1).any(char::is_uppercase))
    });
    hints.truncate(15);
    hints
}

// A generic one-edit rule for short words would change unrelated speech.
// Allow phonetic endings and one omitted unstressed vowel in stylized names.
fn name_variant(input: &str, part: &str, key: &str, target: &str) -> bool {
    if !input.starts_with(char::is_uppercase)
        || !part.starts_with(char::is_uppercase)
        || key.chars().next() != target.chars().next()
    {
        return false;
    }
    if input.chars().count() >= 6
        && part.chars().count() >= 7
        && strsim::levenshtein(key, target) == 1
    {
        return true;
    }
    if !key.is_ascii() || !target.is_ascii() || target.len() < 4 {
        return false;
    }
    if let Some(stem) = target.strip_suffix('q') {
        return key.strip_suffix('k') == Some(stem);
    }
    if part.chars().skip(1).any(char::is_uppercase) {
        if key.len() == target.len() + 1
            && key.ends_with("er")
            && key.strip_suffix("er") == target.strip_suffix('r')
        {
            return true;
        }
        if target.contains('-') && !key.contains('-') {
            let joined = target.replace('-', "");
            if key == joined {
                return true;
            }
            if let Some((stem, suffix)) = target.split_once('-') {
                return suffix.len() == 1
                    && stem.len() >= 4
                    && stem
                        .strip_suffix('e')
                        .is_some_and(|root| key == format!("{root}{suffix}"));
            }
        }
    }
    false
}

// Match complete terms, allowing one spelling variant per phrase.
// Numbers, saved spellings and punctuation boundaries are never consumed.
fn match_len(text: &str, hint: &str, saved: &std::collections::HashSet<String>) -> Option<usize> {
    let mut consumed = 0;
    let mut edited = false;
    for part in hint.split(' ') {
        if consumed > 0 {
            text[consumed..].strip_prefix(' ')?;
            consumed += 1;
        }
        let tail = &text[consumed..];
        let n = tail
            .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .unwrap_or(tail.len());
        let input = &tail[..n];
        let key = input.to_lowercase();
        if n == 0
            || !input.chars().all(|c| c.is_alphabetic() || c == '-')
            || saved.contains(&key)
            || saved.contains(&part.to_lowercase())
        {
            return None;
        }
        let target = part.to_lowercase();
        if key != target {
            if edited || !name_variant(input, part, &key, &target) {
                return None;
            }
            edited = true;
        } else if part == target && input != part {
            // Repeated lowercase terms are useful to ASR, never lowercase the transcript.
            return None;
        }
        consumed += n;
    }
    Some(consumed)
}

pub fn correct(text: &str, hints: &[String], saved: &[String]) -> String {
    use std::sync::LazyLock;
    static WORD: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\w+").unwrap());
    let protected = saved
        .iter()
        .flat_map(|term| term.split_whitespace())
        .map(str::to_lowercase)
        .collect();
    let mut result = String::with_capacity(text.len());
    let mut offset = 0;
    for word in WORD.find_iter(text) {
        let start = word.start();
        if start < offset || text[..start].ends_with('-') {
            continue;
        }
        let mut candidates = hints.iter().filter_map(|hint| {
            match_len(&text[start..], hint, &protected).map(|size| (hint, size))
        });
        if let Some((hint, size)) = candidates.next() {
            if candidates.next().is_none() {
                result.push_str(&text[offset..start]);
                result.push_str(hint);
                offset = start + size;
            }
        }
    }
    result.push_str(&text[offset..]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_names_phrases_acronyms_and_repeated_terms() {
        let hints = extract("I spoke with Meredith about the Ridgeway acquisition and the outstanding diligence items for Acme Holdings. Please ask NASA about diligence.");
        assert_eq!(
            hints,
            ["NASA", "diligence", "Acme Holdings", "Ridgeway", "Meredith"]
        );
        assert_eq!(
            correct("Ask Meredyth about acme holdings, then nasa.", &hints, &[]),
            "Ask Meredith about Acme Holdings, then NASA."
        );
    }

    #[test]
    fn short_stylized_names_and_hyphens() {
        let hints = extract("We use TUNR and SendR alongside Marq and Lume-A.");
        assert_eq!(
            correct("Mark, Luma, Sender and Tuner?", &hints, &[]),
            "Marq, Lume-A, SendR and TUNR?"
        );
        let ordinary = "a tuner, sender, mark, market, later, a 3-tuner setup";
        assert_eq!(correct(ordinary, &hints, &[]), ordinary);
        assert_eq!(correct("Mark", &hints, &["Mark".into()]), "Mark");
    }

    #[test]
    fn ambiguous_or_saved_names_are_untouched() {
        let hints = extract("ask Meredith or Meredyth");
        assert_eq!(
            correct("Meredith and Meredath", &hints, &[]),
            "Meredith and Meredath"
        );
        assert_eq!(
            correct("Meredyth", &extract("ask Meredith"), &["Meredyth".into()]),
            "Meredyth"
        );
    }

    #[test]
    fn preserves_boundaries_numbers_and_unrelated_speech() {
        let hints = extract("ask Meredith at Acme Holdings about NASA");
        let text = "nasa42 _nasa 4nasa Meredyth7 acme, holdings\nacme  holdings meredyth meeting";
        assert_eq!(correct(text, &hints, &[]), text);
        assert_eq!(correct("", &hints, &[]), "");
    }

    #[test]
    fn bounded_and_deduplicated() {
        assert!(extract("123456 Alice@example.org https://Private.com Secret_123").is_empty());
        assert_eq!(extract("ask Meredith or Meredith"), ["Meredith"]);
        let input = ('A'..='Z')
            .map(|c| format!("ask Project{c} "))
            .collect::<String>();
        assert_eq!(extract(&input).len(), 15);
        assert!(extract("One Two Three Four Five Six Seven Eight Nine")
            .iter()
            .all(|s| s.split_whitespace().count() <= 4));
    }

    #[test]
    fn recording_channels_are_single_use() {
        use std::sync::mpsc::channel;
        let (stop, stopped) = channel();
        let (tx, result) = channel();
        let recording = Capture { stop, result };
        drop(recording);
        assert!(stopped.recv().is_err());
        assert!(tx.send(vec!["Private".into()]).is_err());
        assert!(capture(false, || {}).is_none());
    }
}
