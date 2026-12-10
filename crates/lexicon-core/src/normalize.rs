use icu_casemap::CaseMapper;
use unicode_normalization::UnicodeNormalization;

use crate::DictionaryError;

/// Build the shared index/lookup key. Display strings retain their source spelling.
pub fn normalize(text: &str) -> Result<String, DictionaryError> {
    if text.len() > 512 || text.chars().count() > 128 || text.chars().any(char::is_control) {
        return Err(DictionaryError::InvalidQuery);
    }
    let mut words = text.split_whitespace();
    let Some(first) = words.next() else {
        return Err(DictionaryError::InvalidQuery);
    };
    let mut collapsed = first.to_owned();
    for word in words {
        collapsed.push(' ');
        collapsed.push_str(word);
    }
    let canonical: String = collapsed.nfc().collect();
    Ok(CaseMapper::new().fold_string(&canonical).nfc().collect())
}

/// Exclusive upper bound under SQLite's UTF-8 BINARY collation.
pub(crate) fn prefix_end(prefix: &str) -> Option<String> {
    for (offset, ch) in prefix.char_indices().rev() {
        let next = match ch {
            '\u{10ffff}' => continue,
            '\u{d7ff}' => '\u{e000}',
            _ => char::from_u32(ch as u32 + 1).expect("next Unicode scalar"),
        };
        let mut bound = prefix[..offset].to_owned();
        bound.push(next);
        return Some(bound);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_unicode_and_keeps_spelling_distinctions() {
        assert_eq!(normalize("  TAKE  Off ").unwrap(), "take off");
        assert_eq!(normalize("Cafe\u{301}").unwrap(), "café");
        assert_eq!(normalize("STRASSE").unwrap(), normalize("Straße").unwrap());
        assert_eq!(normalize("Don't re-enter").unwrap(), "don't re-enter");
        assert_ne!(normalize("café").unwrap(), normalize("cafe").unwrap());
        assert_ne!(normalize("a’b").unwrap(), normalize("a'b").unwrap());
    }

    #[test]
    fn validates_untrusted_queries() {
        for invalid in [
            "",
            "  ",
            "a\0b",
            "a\nb",
            "a\tb",
            &"a".repeat(129),
            &"😀".repeat(129),
        ] {
            assert!(matches!(
                normalize(invalid),
                Err(DictionaryError::InvalidQuery)
            ));
        }
        assert!(normalize(&"😀".repeat(128)).is_ok());
        assert_eq!(normalize("'; <b> & \"").unwrap(), "'; <b> & \"");
    }

    #[test]
    fn prefix_carry_and_surrogate_gap() {
        assert_eq!(prefix_end("café").as_deref(), Some("cafê"));
        assert_eq!(prefix_end("a\u{10ffff}").as_deref(), Some("b"));
        assert_eq!(prefix_end("\u{d7ff}").as_deref(), Some("\u{e000}"));
        assert!(prefix_end("\u{10ffff}\u{10ffff}").is_none());
    }
}
