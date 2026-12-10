use std::collections::HashMap;

use lexicon_core::{EntryId, MatchKind, SearchHit, SenseId};
use zbus::{OwnedVariant, Str};

pub(crate) const MAX_RESULTS: usize = 3;
const MAX_ID_BYTES: usize = 3 + 512 * 2 + 1 + 512 * 2;

pub(crate) type RemoteMatch = (
    String,
    String,
    String,
    i32,
    f64,
    HashMap<String, OwnedVariant>,
);

pub(crate) fn to_matches(hits: Vec<SearchHit>) -> Vec<RemoteMatch> {
    let suggestions = hits
        .first()
        .is_some_and(|hit| hit.kind == MatchKind::Prefix);
    hits.into_iter()
        .take_while(|hit| suggestions || hit.kind != MatchKind::Prefix)
        .take(MAX_RESULTS)
        .map(|hit| {
            let sense = hit.preview_sense;
            let category_relevance = match hit.kind {
                MatchKind::Exact => 70,
                MatchKind::Inflected => 50,
                MatchKind::Prefix => 30,
            };
            let pos = sense.part_of_speech.label();
            let title = if suggestions {
                format!("{} — {} (suggestion)", hit.lemma, pos)
            } else {
                format!("{} — {}", hit.lemma, pos)
            };
            (
                result_id(&hit.entry_id, &sense.id),
                title,
                "accessories-dictionary-symbolic".into(),
                category_relevance,
                hit.score,
                HashMap::from([
                    ("category".into(), Str::from("Dictionary").into()),
                    (
                        "subtext".into(),
                        Str::from(preview(&sense.definition)).into(),
                    ),
                    ("multiline".into(), false.into()),
                ]),
            )
        })
        .collect()
}

fn result_id(entry: &EntryId, sense: &SenseId) -> String {
    format!(
        "v1:{}:{}",
        hex::encode(entry.as_str()),
        hex::encode(sense.as_str())
    )
}

pub(crate) fn parse_result_id(id: &str) -> Option<(EntryId, SenseId)> {
    if id.len() > MAX_ID_BYTES {
        return None;
    }
    let (entry, sense) = id.strip_prefix("v1:")?.split_once(':')?;
    let decode = |part: &str| {
        if part.len() > 1024
            || part
                .bytes()
                .any(|b| !matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return None;
        }
        String::from_utf8(hex::decode(part).ok()?).ok()
    };
    Some((
        EntryId::parse(decode(entry)?).ok()?,
        SenseId::parse(decode(sense)?).ok()?,
    ))
}

fn preview(text: &str) -> String {
    let text = text.trim();
    match text.char_indices().nth(140) {
        Some((offset, _)) => format!("{}…", text[..offset].trim_end()),
        None => text.into(),
    }
}

#[cfg(test)]
mod tests {
    use lexicon_core::{PartOfSpeech, SensePreview};

    use super::*;

    #[test]
    fn ids_are_canonical_and_round_trip() {
        let entry = EntryId::parse("test:café-n").unwrap();
        let sense = SenseId::parse("test:café-1").unwrap();
        let id = result_id(&entry, &sense);
        assert_eq!(parse_result_id(&id), Some((entry, sense)));
        for bad in [
            "v2:746573743a61:746573743a62",
            "v1:746573743A61:746573743a62",
            "v1:746573743a61:ff",
            "v1:746573743a61:",
            "v1:746573743a61:746573743a62:00",
            "v1:123:456",
            "v1::",
        ] {
            assert_eq!(parse_result_id(bad), None, "{bad}");
        }
        assert!(parse_result_id(&"a".repeat(MAX_ID_BYTES + 1)).is_none());
    }

    #[test]
    fn truncates_without_splitting_unicode_and_keeps_plain_text() {
        assert_eq!(preview(&"🍀".repeat(140)), "🍀".repeat(140));
        assert_eq!(preview(&"🍀".repeat(141)), format!("{}…", "🍀".repeat(140)));
        assert_eq!(
            preview("Words with <angle> brackets & quotes"),
            "Words with <angle> brackets & quotes"
        );
    }

    #[test]
    fn only_offers_prefix_suggestions_when_direct_hits_are_absent() {
        let hit = |kind, i| SearchHit {
            entry_id: EntryId::parse("test:word").unwrap(),
            lemma: "word".into(),
            kind,
            score: 0.6,
            preview_sense: SensePreview {
                id: SenseId::parse(format!("test:word-{i}")).unwrap(),
                part_of_speech: PartOfSpeech::Noun,
                definition: "Fixture definition".into(),
                source_id: "test".into(),
            },
        };
        let direct = to_matches(vec![
            hit(MatchKind::Exact, 0),
            hit(MatchKind::Inflected, 1),
            hit(MatchKind::Prefix, 2),
        ]);
        assert_eq!(direct.iter().map(|row| row.3).collect::<Vec<_>>(), [70, 50]);
        let suggestions = to_matches((0..6).map(|i| hit(MatchKind::Prefix, i)).collect());
        assert_eq!(suggestions.len(), 3);
        assert!(
            suggestions
                .iter()
                .all(|row| row.3 == 30 && row.1.ends_with("(suggestion)"))
        );
    }
}
