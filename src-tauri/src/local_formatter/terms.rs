use regex::Regex;

/// Apply explicitly registered site-code spelling, without guessing that an
/// arbitrary three-letter word and two digits (such as 'May 07') is a code.
pub fn normalize_site_codes(text: &str, custom_words: &[String]) -> Result<String, String> {
    let site_code = Regex::new(r"^[A-Za-z]{3}[0-9]{2}$").map_err(|e| e.to_string())?;
    let mut result = text.to_owned();
    for word in custom_words {
        if !site_code.is_match(word) {
            continue;
        }
        let pattern = Regex::new(&format!(r"(?i)\b{}[\t ]*{}\b", &word[..3], &word[3..]))
            .map_err(|e| e.to_string())?;
        result = pattern
            .replace_all(&result, regex::NoExpand(word))
            .into_owned();
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::normalize_site_codes;
    #[test]
    fn site_codes_keep_preferred_spelling_and_leading_zeros() {
        let terms = vec!["DAN07".into(), "AVC43".into(), "EAT02".into()];
        assert_eq!(
            normalize_site_codes(
                "At Dan 07, check avc43 and Eat 02. May 07 is a date.",
                &terms
            )
            .unwrap(),
            "At DAN07, check AVC43 and EAT02. May 07 is a date."
        );
    }
    #[test]
    fn does_not_guess_unknown_values_or_modify_embedded_strings() {
        let terms = vec!["DAN07".into()];
        let text = "Dan 7, DAN70, DAN070, ADAN07, DAN07A, May 07";
        assert_eq!(normalize_site_codes(text, &terms).unwrap(), text);
        assert_eq!(normalize_site_codes("Dan 07", &[]).unwrap(), "Dan 07");
    }
    #[test]
    fn normalization_cannot_hide_a_changed_numeric_value() {
        let output = normalize_site_codes("DAN7", &["DAN07".into()]).unwrap();
        assert_eq!(output, "DAN7");
    }
}
