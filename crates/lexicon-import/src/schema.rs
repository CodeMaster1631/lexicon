use std::path::Path;

use lexicon_core::{EntryId, SenseId, SqliteDictionary, normalize};
use roxmltree::Node;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Params, Transaction, params};

use crate::Result;
use crate::wordnet::{
    SourceSpec, attribute, check_children, children, only_child, part_of_speech, text,
};

const SCHEMA: &str = include_str!("../../../data/migrations/001-dictionary.sql");

pub(crate) fn populate(
    connection: &mut Connection,
    lexicon: Node<'_, '_>,
    source: &SourceSpec,
) -> Result<()> {
    connection.pragma_update(None, "foreign_keys", true)?;
    let tx = connection.transaction()?;
    tx.execute_batch(SCHEMA)?;
    insert(
        &tx,
        "INSERT INTO sources(id, name, version, language, format, license, license_url, url, sha256, attribution)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![source.id, source.name, source.version, source.language, source.format,
                source.license, source.license_url, source.url, source.sha256, source.attribution],
    )?;
    let mut metadata = tx.prepare_cached("INSERT INTO metadata(key, value) VALUES (?1, ?2)")?;
    metadata.execute(["importer_version", env!("CARGO_PKG_VERSION")])?;
    if source.id == "oewn" {
        metadata.execute([
            "open_english_wordnet_license",
            include_str!("../../../data/licenses/Open-English-WordNet-LICENSE.txt"),
        ])?;
        metadata.execute([
            "princeton_wordnet_notice",
            include_str!("../../../data/licenses/WNDB_License.txt"),
        ])?;
    }
    drop(metadata);

    for node in children(lexicon, "Synset") {
        let id = qualify(source, attribute(node, "id")?);
        save_synset(&tx, node, &id, source).map_err(|error| format!("Synset {id}: {error}"))?;
    }
    for node in children(lexicon, "LexicalEntry") {
        let id = EntryId::parse(qualify(source, attribute(node, "id")?))?;
        save_entry(&tx, node, &id, source)
            .map_err(|error| format!("Entry {}: {error}", id.as_str()))?;
    }
    if children(lexicon, "LexicalEntry").next().is_none() {
        return Err("The lexicon has no lexical entries".into());
    }
    tx.execute_batch("ANALYZE;")?;
    verify(&tx)?;
    tx.commit()?;
    Ok(())
}

fn save_synset(
    tx: &Transaction<'_>,
    node: Node<'_, '_>,
    id: &str,
    source: &SourceSpec,
) -> Result<()> {
    check_children(
        node,
        &["Definition", "Example", "ILIDefinition", "SynsetRelation"],
    )?;
    let mut definitions = children(node, "Definition");
    let primary = definitions.next().ok_or("Missing <Definition>")?;
    insert(
        tx,
        "INSERT INTO synsets(id, source_id, pos, definition) VALUES (?1, ?2, ?3, ?4)",
        params![id, source.id, part_of_speech(node)?, text(primary)?],
    )?;
    for (seq, definition) in definitions.enumerate() {
        insert(
            tx,
            "INSERT INTO additional_definitions(synset_id, seq, text) VALUES (?1, ?2, ?3)",
            params![id, seq as i64, text(definition)?],
        )?;
    }
    for (seq, example) in children(node, "Example").enumerate() {
        insert(
            tx,
            "INSERT INTO examples(synset_id, seq, text) VALUES (?1, ?2, ?3)",
            params![id, seq as i64, text(example)?],
        )?;
    }
    Ok(())
}

fn save_entry(
    tx: &Transaction<'_>,
    node: Node<'_, '_>,
    id: &EntryId,
    source: &SourceSpec,
) -> Result<()> {
    check_children(node, &["Lemma", "Form", "Sense"])?;
    let lemma = only_child(node, "Lemma")?;
    check_children(lemma, &["Pronunciation"])?;
    part_of_speech(lemma)?;
    let spelling = attribute(lemma, "writtenForm")?;
    let key = normalize(spelling)?;
    insert(
        tx,
        "INSERT INTO entries(id, source_id, lemma, lemma_key, language) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id.as_str(), source.id, spelling, key, source.language],
    )?;
    for form in children(node, "Form") {
        check_children(form, &[])?;
        let form_key = normalize(attribute(form, "writtenForm")?)?;
        insert(
            tx,
            "INSERT INTO forms(form_key, entry_id) VALUES (?1, ?2) ON CONFLICT(form_key, entry_id) DO NOTHING",
            params![form_key, id.as_str()],
        )?;
    }
    for (seq, pronunciation) in children(lemma, "Pronunciation").enumerate() {
        insert(
            tx,
            "INSERT INTO pronunciations(entry_id, seq, text, variety) VALUES (?1, ?2, ?3, ?4)",
            params![
                id.as_str(),
                seq as i64,
                text(pronunciation)?,
                pronunciation.attribute("variety")
            ],
        )?;
    }
    let mut senses = children(node, "Sense").peekable();
    if senses.peek().is_none() {
        return Err("Missing <Sense>".into());
    }
    for (order, sense) in senses.enumerate() {
        check_children(sense, &["SenseRelation", "SenseExample", "Count"])?;
        let sense_id = SenseId::parse(qualify(source, attribute(sense, "id")?))?;
        let target = qualify(source, attribute(sense, "synset")?);
        insert(
            tx,
            "INSERT INTO senses(id, entry_id, synset_id, sense_order) VALUES (?1, ?2, ?3, ?4)",
            params![sense_id.as_str(), id.as_str(), target, order as i64],
        )
        .map_err(|error| format!("Sense {} references {target}: {error}", sense_id.as_str()))?;
        for (seq, example) in children(sense, "SenseExample").enumerate() {
            insert(
                tx,
                "INSERT INTO sense_examples(sense_id, seq, text) VALUES (?1, ?2, ?3)",
                params![sense_id.as_str(), seq as i64, text(example)?],
            )?;
        }
    }
    Ok(())
}

fn qualify(source: &SourceSpec, id: &str) -> String {
    format!("{}:{id}", source.id)
}

fn insert(tx: &Transaction<'_>, sql: &str, values: impl Params) -> Result<()> {
    tx.prepare_cached(sql)?.execute(values)?;
    Ok(())
}

pub(crate) fn verify(connection: &Connection) -> Result<()> {
    let integrity: String =
        connection.pragma_query_value(None, "integrity_check", |row| row.get(0))?;
    if integrity != "ok" {
        return Err(format!("SQLite integrity check failed: {integrity}").into());
    }
    let violation: Option<String> = connection
        .query_row(
            "SELECT \"table\" FROM pragma_foreign_key_check LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(table) = violation {
        return Err(format!("SQLite foreign-key check failed in {table}").into());
    }
    Ok(())
}

pub(crate) fn check(path: &Path) -> Result<()> {
    SqliteDictionary::open(path)?;
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.pragma_update(None, "trusted_schema", false)?;
    verify(&connection)?;
    Ok(())
}

pub(crate) fn print_statistics(path: &Path) -> Result<()> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let counts: (i64, i64, i64, i64, i64, i64, i64) = connection.query_row(
        "SELECT (SELECT count(*) FROM entries), (SELECT count(*) FROM senses),
                (SELECT count(*) FROM synsets), (SELECT count(*) FROM forms),
                (SELECT count(*) FROM examples) + (SELECT count(*) FROM sense_examples),
                (SELECT count(*) FROM pronunciations), (SELECT count(*) FROM additional_definitions)",
        [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?)),
    )?;
    let (entries, senses, synsets, forms, examples, pronunciations, extra_definitions) = counts;
    println!(
        "{entries} entries, {senses} senses, {synsets} synsets, {forms} forms, {examples} examples, {pronunciations} pronunciations, {extra_definitions} additional definitions"
    );
    Ok(())
}
