use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::{Compression, write::GzEncoder};
use lexicon_core::{
    DictionaryError, DictionaryStore, EntryId, MatchKind, SearchOptions, SenseId, SqliteDictionary,
};
use sha2::{Digest, Sha256};

use crate::{import, schema, wordnet::SourceSpec};

const FIXTURE: &str = include_str!("../../../tests/fixtures/wordnet.xml");

fn archive(dir: &Path, xml: &str) -> (PathBuf, SourceSpec) {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
    gzip.write_all(xml.as_bytes()).unwrap();
    let bytes = gzip.finish().unwrap();
    let path = dir.join("input.xml.gz");
    std::fs::write(&path, &bytes).unwrap();
    let source = SourceSpec {
        id: "fixture".into(),
        name: "Synthetic fixture".into(),
        version: "1".into(),
        language: "en".into(),
        format: "WN-LMF 1.3 (gzip)".into(),
        url: "https://example.invalid/fixture.xml.gz".into(),
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        license: "CC0-1.0".into(),
        license_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
        attribution: "Lexicon test fixture".into(),
    };
    (path, source)
}

#[test]
fn imports_and_searches_the_fixture() {
    let temp = tempfile::tempdir().unwrap();
    let (archive, source) = archive(temp.path(), FIXTURE);
    let output = temp.path().join("dictionary.sqlite");
    import(&archive, &output, false, &source).unwrap();
    schema::check(&output).unwrap();
    let db = SqliteDictionary::open(output).unwrap();
    let options = SearchOptions::default();
    let hits = db.search(" BAT ", options).unwrap();
    let order: Vec<_> = hits
        .iter()
        .map(|hit| (hit.preview_sense.id.as_str(), hit.kind))
        .collect();
    assert_eq!(
        order,
        [
            ("fixture:bat-n-1", MatchKind::Exact),
            ("fixture:bat-v-1", MatchKind::Exact),
            ("fixture:bat-n-2", MatchKind::Exact),
            ("fixture:batter-v-1", MatchKind::Inflected),
            ("fixture:batfish-n-1", MatchKind::Prefix),
        ]
    );
    assert!(hits[2].score > hits[3].score && hits[3].score > hits[4].score);
    assert_eq!(
        db.search(
            "bat",
            SearchOptions {
                allow_prefix: false,
                ..options
            }
        )
        .unwrap()
        .len(),
        4
    );
    assert_eq!(
        db.search(
            "bat",
            SearchOptions {
                limit: 1,
                ..options
            }
        )
        .unwrap(),
        hits[..1]
    );
    assert!(
        db.search(
            "bat",
            SearchOptions {
                limit: 0,
                ..options
            }
        )
        .unwrap()
        .is_empty()
    );
    assert_eq!(
        db.search(" TAkE Off ", options).unwrap()[0].lemma,
        "take off"
    );
    assert_eq!(
        db.search("took off", options).unwrap()[0].kind,
        MatchKind::Inflected
    );
    assert_eq!(
        db.search("bats", options).unwrap()[0].entry_id.as_str(),
        "fixture:bat-n"
    );
    assert_eq!(db.search("CAFE\u{301}", options).unwrap()[0].lemma, "Café");
    assert_eq!(
        db.search("caf", options).unwrap()[0].kind,
        MatchKind::Prefix
    );
    for query in [
        "b",
        "cafe",
        "ca%",
        "ca_",
        "'; DROP TABLE entries; --",
        "<b>",
        "unknown",
    ] {
        assert!(db.search(query, options).unwrap().is_empty(), "{query}");
    }

    let entry = db.entry(&hits[0].entry_id).unwrap().unwrap();
    assert_eq!(entry.lemma, "Bat");
    assert_eq!(entry.pronunciations.len(), 2);
    assert_eq!(entry.pronunciations[1].variety.as_deref(), Some("GB"));
    assert_eq!(entry.senses.len(), 2);
    let sense = db.sense(&hits[0].preview_sense.id).unwrap().unwrap();
    assert_eq!(sense, entry.senses[0]);
    assert_eq!(sense.entry_id, entry.id);
    assert_eq!(
        sense.preview.definition,
        "Fixture definition for a tool & its use."
    );
    assert_eq!(
        sense.additional_definitions,
        ["Alternate fixture definition."]
    );
    assert_eq!(
        sense.examples,
        ["Fixture example for this sense.", "Shared fixture example."]
    );
    assert_eq!(sense.synonyms, ["club"]);
    assert_eq!(db.source("fixture").unwrap().unwrap().sha256, source.sha256);
    assert!(
        db.entry(&EntryId::parse("fixture:missing").unwrap())
            .unwrap()
            .is_none()
    );
    assert!(
        db.sense(&SenseId::parse("fixture:missing").unwrap())
            .unwrap()
            .is_none()
    );
    for id in [
        "",
        "fixture",
        "fixture:",
        "fixture:bad\nID",
        ":lookup",
        "../../fixture:foo",
        "fixture:other:id",
    ] {
        assert!(matches!(
            SenseId::parse(id),
            Err(DictionaryError::InvalidId)
        ));
    }
}

#[test]
fn validates_and_preserves_outputs_on_failure() {
    let temp = tempfile::tempdir().unwrap();
    let (path, mut source) = archive(temp.path(), FIXTURE);
    let output = temp.path().join("dictionary.sqlite");
    source.sha256 = "0".repeat(64);
    assert!(
        import(&path, &output, false, &source)
            .unwrap_err()
            .to_string()
            .contains("SHA-256")
    );
    assert!(!output.exists());

    let not_gzip = b"invalid gzip";
    std::fs::write(&path, not_gzip).unwrap();
    source.sha256 = format!("{:x}", Sha256::digest(not_gzip));
    assert!(import(&path, &output, false, &source).is_err());
    assert!(!output.exists());

    let (path, source) = archive(temp.path(), FIXTURE);
    import(&path, &output, false, &source).unwrap();
    let before = std::fs::read(&output).unwrap();
    let other = temp.path().join("other.sqlite");
    import(&path, &other, false, &source).unwrap();
    // For a repeated build with this fixture and SQLite version.
    assert_eq!(before, std::fs::read(&other).unwrap());
    assert!(import(&path, &output, false, &source).is_err());

    for (xml, message) in [
        (
            FIXTURE.replace("id=\"bat-v\"", "id=\"bat-n\""),
            "UNIQUE constraint",
        ),
        (
            FIXTURE.replace("id=\"bat-v-1\"", "id=\"bat-n-1\""),
            "UNIQUE constraint",
        ),
        (
            FIXTURE.replace("synset=\"tool\"", "synset=\"missing\""),
            "FOREIGN KEY constraint",
        ),
        (
            FIXTURE.replace("Fixture definition for a fish.", "    "),
            "Empty <Definition>",
        ),
        (
            FIXTURE.replace("<Lemma ", "<Unexpected "),
            "expected 'Unexpected' tag",
        ),
        (
            FIXTURE
                .replace("<Pronunciation", "<Unexpected")
                .replace("</Pronunciation>", "</Unexpected>"),
            "Unexpected <Unexpected>",
        ),
        (
            FIXTURE.replace("version=\"1\"", "version=\"2\""),
            "does not match",
        ),
        (
            FIXTURE.replace(
                "<LexicalResource>",
                "<!DOCTYPE LexicalResource [<!ENTITY injected 'bad'>]><LexicalResource>",
            ),
            "DTD",
        ),
    ] {
        let (path, source) = archive(temp.path(), &xml);
        let error = import(&path, &output, true, &source)
            .unwrap_err()
            .to_string();
        assert!(
            error.to_lowercase().contains(&message.to_lowercase()),
            "{error}"
        );
        assert_eq!(before, std::fs::read(&output).unwrap());
    }
    let prior = SqliteDictionary::open(&output).unwrap();
    let changed = FIXTURE.replace(
        "Fixture definition for an animal.",
        "Updated fixture animal.",
    );
    let (path, source) = archive(temp.path(), &changed);
    import(&path, &output, true, &source).unwrap();
    let id = SenseId::parse("fixture:bat-n-2").unwrap();
    assert_eq!(
        prior.sense(&id).unwrap().unwrap().preview.definition,
        "Fixture definition for an animal."
    );
    assert_eq!(
        SqliteDictionary::open(&output)
            .unwrap()
            .sense(&id)
            .unwrap()
            .unwrap()
            .preview
            .definition,
        "Updated fixture animal."
    );
}

#[test]
#[ignore = "requires an explicit full WordNet import and LEXICON_TEST_DATABASE"]
fn looks_up_the_full_wordnet() {
    let db = SqliteDictionary::open(std::env::var_os("LEXICON_TEST_DATABASE").unwrap()).unwrap();
    let source = db.source("oewn").unwrap().unwrap();
    assert_eq!(source.version, "2025");
    assert_eq!(source.sha256, crate::wordnet::source_spec().unwrap().sha256);
    let options = SearchOptions::default();
    for query in ["serendipity", "take off", "SEÑOR"] {
        let hits = db.search(query, options).unwrap();
        let first = hits
            .first()
            .unwrap_or_else(|| panic!("missing WordNet entry for {query}"));
        assert_eq!(first.kind, MatchKind::Exact, "{query}");
        assert!(!first.preview_sense.definition.is_empty());
        let sense = db.sense(&first.preview_sense.id).unwrap().unwrap();
        assert_eq!(sense.entry_id, first.entry_id);
        assert!(db.entry(&first.entry_id).unwrap().is_some());
    }
    assert_eq!(
        db.search("aardwolves", options).unwrap()[0].kind,
        MatchKind::Inflected
    );
    let prefix = db.search("serendipi", options).unwrap();
    assert!(
        prefix
            .iter()
            .any(|hit| hit.kind == MatchKind::Prefix && hit.lemma == "serendipity")
    );
}

#[test]
#[ignore = "writes the fixture database for the private KRunner smoke test"]
fn write_runner_fixture() {
    let output = PathBuf::from(std::env::var_os("LEXICON_TEST_FIXTURE_OUTPUT").unwrap());
    let temporary = tempfile::tempdir().unwrap();
    let (path, source) = archive(temporary.path(), FIXTURE);
    import(&path, &output, false, &source).unwrap();
}
