use std::collections::HashMap;

fn words(text: &str) -> String {
    // Smart punctuation is a presentation change, not removal of a negation.
    text.replace(['’', '‘', 'ʼ'], "'")
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Remove an accidentally repeated list item only when the source contains it
/// fewer times. Deliberately repeated source items remain repeated.
pub fn validate(source: &str, output: &str) -> Result<String, String> {
    if output.contains("<transcript>") || output.contains("</transcript>") {
        return Err("Formatter returned transcript markup".into());
    }
    if output.chars().count() > source.chars().count().saturating_mul(3) {
        return Err("Formatter expanded the transcript excessively; keeping the original".into());
    }
    let source_words = words(source);
    let mut seen = HashMap::<String, usize>::new();
    let mut lines = Vec::new();
    for line in output.lines() {
        let stripped = line.trim_start();
        let item = stripped
            .strip_prefix("- ")
            .or_else(|| stripped.strip_prefix("* "))
            .or_else(|| stripped.strip_prefix("• "));
        if let Some(item) = item {
            let key = words(item);
            if !key.is_empty() {
                let occurrences = source_words.match_indices(&key).count();
                let count = seen.entry(key).or_default();
                *count += 1;
                if occurrences > 0 && *count > occurrences {
                    continue;
                }
            }
        }
        lines.push(line);
    }
    let result = lines.join("\n").trim().to_owned();
    let output_words = words(&result);
    const NEGATIONS: &[&str] = &[
        "not", "never", "without", "cannot", "can't", "won't", "don't", "doesn't", "didn't",
        "hasn't", "haven't", "isn't", "aren't", "wasn't", "weren't",
    ];
    let negatives = |text: &str| {
        text.split_whitespace()
            .filter(|w| NEGATIONS.contains(w))
            .count()
    };
    if negatives(&output_words) < negatives(&source_words) {
        return Err("Formatter omitted a negation; keeping the original transcript".into());
    }
    let number = regex::Regex::new(r"\d+(?:[.,]\d+)*").map_err(|e| e.to_string())?;
    let inventory = |text: &str| {
        let mut found = HashMap::<String, usize>::new();
        for value in number.find_iter(text) {
            *found.entry(value.as_str().replace(',', "")).or_default() += 1;
        }
        found
    };
    let actual = inventory(&result);
    let corrections = regex::Regex::new(r"(?i)\b\d+(?:[.,]\d+)*\s*,?\s*(?:no|sorry|actually|correction|i mean|make that)\s*,?\s*(\d+(?:[.,]\d+)*)")
        .map_err(|e| e.to_string())?;
    let corrected_source = corrections.replace_all(source, "$1");
    for (value, count) in inventory(&corrected_source) {
        if actual.get(&value).copied().unwrap_or(0) < count {
            return Err(
                "Formatter changed or omitted a number; keeping the original transcript".into(),
            );
        }
    }
    if result.is_empty() {
        return Err("Formatter returned no text".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::validate;
    #[test]
    fn typographic_apostrophes_do_not_look_like_deleted_negations() {
        assert!(validate(
            "I don't agree and we haven't waived rights",
            "I don’t agree, and we haven’t waived rights."
        )
        .is_ok());
        assert!(validate("I can’t approve it", "I can't approve it.").is_ok());
        assert!(validate("I don't agree", "I agree.").is_err());
        assert!(validate("We haven’t waived rights", "We have waived rights.").is_err());
    }
    #[test]
    fn rejects_excessive_expansion() {
        assert!(validate("Hi", "Here is a detailed essay you did not dictate").is_err());
        assert!(validate("Hi", "Hi.").is_ok());
    }
    #[test]
    fn retains_amounts_and_negations() {
        assert!(validate("1250 not 1520", "$1,250, not $1,520.").is_ok());
        assert!(validate("1250 not 1520", "$1,250.").is_err());
        assert!(validate("we have not waived rights", "We have waived rights.").is_err());
        assert!(validate("12.50", "1250").is_err());
        assert!(validate("at 3 no 4 pm", "At 4 pm.").is_ok());
    }
    #[test]
    fn removes_generated_duplicate_but_keeps_source_duplicates() {
        let result = validate(
            "oat milk two apples bread",
            "- Oat milk\n- Two apples\n- Two apples\n- Bread",
        )
        .unwrap();
        assert_eq!(result, "- Oat milk\n- Two apples\n- Bread");
        let repeated = "- Two apples\n- Two apples";
        assert_eq!(
            validate("two apples two apples", repeated).unwrap(),
            repeated
        );
    }
}
