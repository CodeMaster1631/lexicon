/// Extract the term for the explicitly prefixed dictionary query.
pub fn definition_term(query: &str) -> Option<&str> {
    // Bound the input before scanning it, allowing space for the trigger.
    if query.len() > 544 || query.chars().any(char::is_control) {
        return None;
    }

    let (keyword, term) = query.trim().split_once(char::is_whitespace)?;
    if !keyword.eq_ignore_ascii_case("define") && !keyword.eq_ignore_ascii_case("dict") {
        return None;
    }
    let term = term.trim();
    (!term.is_empty() && term.len() <= 512 && term.chars().count() <= 128).then_some(term)
}

#[cfg(test)]
mod tests {
    use super::definition_term;

    #[test]
    fn accepts_only_explicit_keywords_and_preserves_the_term() {
        assert_eq!(definition_term("define serendipity"), Some("serendipity"));
        assert_eq!(definition_term(" DICT  Take Off "), Some("Take Off"));
        assert_eq!(definition_term("define\u{a0}café"), Some("café"));
        assert_eq!(definition_term("dict don't"), Some("don't"));
        for query in [
            "",
            "define ",
            "serendipity",
            "defineserendipity",
            "def word",
            "define\nword",
            "dict word\0",
        ] {
            assert_eq!(definition_term(query), None, "{query:?}");
        }
        assert_eq!(
            definition_term(&format!("define {}", "a".repeat(129))),
            None
        );
        assert_eq!(definition_term(&" ".repeat(1000)), None);
    }
}
