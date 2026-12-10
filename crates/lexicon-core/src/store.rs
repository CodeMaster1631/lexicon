use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags, OptionalExtension, Params, Row, params};

use crate::normalize::prefix_end;
use crate::{
    DictionaryError, Entry, EntryId, MatchKind, Pronunciation, SearchHit, SearchOptions, Sense,
    SenseId, SensePreview, Source, normalize,
};

const APPLICATION_ID: i64 = 0x4C455849;
const SCHEMA_VERSION: i64 = 1;
const MAX_HITS: usize = 30;

pub trait DictionaryStore {
    fn search(
        &self,
        query: &str,
        options: SearchOptions,
    ) -> Result<Vec<SearchHit>, DictionaryError>;
    fn entry(&self, id: &EntryId) -> Result<Option<Entry>, DictionaryError>;
    fn sense(&self, id: &SenseId) -> Result<Option<Sense>, DictionaryError>;
    fn source(&self, id: &str) -> Result<Option<Source>, DictionaryError>;
}

pub struct SqliteDictionary {
    connection: Connection,
}

impl SqliteDictionary {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DictionaryError> {
        let path = path.as_ref();
        match path.metadata() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(DictionaryError::MissingDatabase(path.to_owned()));
            }
            Err(error) => return Err(DictionaryError::Io(error)),
            Ok(_) => {}
        }

        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        connection.busy_timeout(Duration::from_millis(100))?;
        connection.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;")?;
        let application_id =
            connection.pragma_query_value(None, "application_id", |row| row.get(0))?;
        let version = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if application_id != APPLICATION_ID || version != SCHEMA_VERSION {
            return Err(DictionaryError::IncompatibleSchema {
                application_id,
                version,
            });
        }
        Ok(Self { connection })
    }

    /// Apply the caller's deadline to SQLite work for one operation on this connection.
    pub fn read_before<T>(
        &mut self,
        deadline: Instant,
        read: impl FnOnce(&Self) -> Result<T, DictionaryError>,
    ) -> Result<T, DictionaryError> {
        if Instant::now() >= deadline {
            return Err(DictionaryError::Busy);
        }
        self.connection
            .progress_handler(1000, Some(move || Instant::now() >= deadline))?;
        let result = read(self);
        self.connection.progress_handler(0, None::<fn() -> bool>)?;
        result
    }

    pub fn has_entry_sense(
        &self,
        entry: &EntryId,
        sense: &SenseId,
    ) -> Result<bool, DictionaryError> {
        Ok(self
            .connection
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM senses WHERE id=?1 AND entry_id=?2)")?
            .query_row(params![sense.as_str(), entry.as_str()], |row| row.get(0))?)
    }

    fn append_hits(
        &self,
        hits: &mut Vec<SearchHit>,
        sql: &str,
        parameters: impl Params,
        kind: MatchKind,
    ) -> Result<(), DictionaryError> {
        let mut statement = self.connection.prepare_cached(sql)?;
        let mut rows = statement.query(parameters)?;
        while let Some(row) = rows.next()? {
            hits.push(SearchHit {
                entry_id: EntryId::parse(row.get::<_, String>(4)?)?,
                lemma: row.get(5)?,
                kind,
                score: kind.score(),
                preview_sense: preview(row)?,
            });
        }
        Ok(())
    }

    fn load_senses(&self, sql: &str, key: &str) -> Result<Vec<Sense>, DictionaryError> {
        let mut statement = self.connection.prepare_cached(sql)?;
        let mut rows = statement.query([key])?;
        let mut senses = Vec::new();
        while let Some(row) = rows.next()? {
            let read_list = |index| -> Result<Vec<String>, DictionaryError> {
                serde_json::from_str(&row.get::<_, String>(index)?)
                    .map_err(|_| DictionaryError::Corrupt)
            };
            let mut examples = read_list(6)?;
            examples.extend(read_list(7)?);
            senses.push(Sense {
                preview: preview(row)?,
                entry_id: EntryId::parse(row.get::<_, String>(4)?)?,
                additional_definitions: read_list(5)?,
                examples,
                synonyms: read_list(8)?,
            });
        }
        Ok(senses)
    }
}

impl DictionaryStore for SqliteDictionary {
    fn search(
        &self,
        query: &str,
        options: SearchOptions,
    ) -> Result<Vec<SearchHit>, DictionaryError> {
        let key = normalize(query)?;
        let limit = options.limit.min(MAX_HITS);
        let mut hits = Vec::with_capacity(limit);
        if limit == 0 {
            return Ok(hits);
        }

        self.append_hits(
            &mut hits,
            EXACT,
            params![key, limit as i64],
            MatchKind::Exact,
        )?;
        if hits.len() < limit {
            let remaining = limit - hits.len();
            self.append_hits(
                &mut hits,
                FORMS,
                params![key, remaining as i64],
                MatchKind::Inflected,
            )?;
        }
        if options.allow_prefix && key.chars().count() >= 2 && hits.len() < limit {
            let remaining = limit - hits.len();
            if let Some(end) = prefix_end(&key) {
                self.append_hits(
                    &mut hits,
                    PREFIX,
                    params![key, end, remaining as i64],
                    MatchKind::Prefix,
                )?;
            } else {
                self.append_hits(
                    &mut hits,
                    PREFIX_TAIL,
                    params![key, remaining as i64],
                    MatchKind::Prefix,
                )?;
            }
        }
        Ok(hits)
    }

    fn entry(&self, id: &EntryId) -> Result<Option<Entry>, DictionaryError> {
        let header = self
            .connection
            .prepare_cached("SELECT lemma, language FROM entries WHERE id=?1")?
            .query_row([id.as_str()], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        let Some((lemma, language)) = header else {
            return Ok(None);
        };
        let mut statement = self.connection.prepare_cached(
            "SELECT text, variety FROM pronunciations WHERE entry_id=?1 ORDER BY seq",
        )?;
        let pronunciations = statement
            .query_map([id.as_str()], |row| {
                Ok(Pronunciation {
                    text: row.get(0)?,
                    variety: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(Entry {
            id: id.clone(),
            lemma,
            language,
            pronunciations,
            senses: self.load_senses(ENTRY_SENSES, id.as_str())?,
        }))
    }

    fn sense(&self, id: &SenseId) -> Result<Option<Sense>, DictionaryError> {
        Ok(self.load_senses(ONE_SENSE, id.as_str())?.into_iter().next())
    }

    fn source(&self, id: &str) -> Result<Option<Source>, DictionaryError> {
        Ok(self.connection.prepare_cached(
            "SELECT id, name, version, license, license_url, url, sha256, attribution FROM sources WHERE id=?1",
        )?.query_row([id], |row| {
            Ok(Source {
                id: row.get(0)?, name: row.get(1)?, version: row.get(2)?, license: row.get(3)?,
                license_url: row.get(4)?, url: row.get(5)?, sha256: row.get(6)?, attribution: row.get(7)?,
            })
        }).optional()?)
    }
}

fn preview(row: &Row<'_>) -> Result<SensePreview, DictionaryError> {
    Ok(SensePreview {
        id: SenseId::parse(row.get::<_, String>(0)?)?,
        part_of_speech: row.get::<_, String>(1)?.into(),
        definition: row.get(2)?,
        source_id: row.get(3)?,
    })
}

const EXACT: &str = "
SELECT s.id, y.pos, y.definition, y.source_id, e.id, e.lemma
FROM entries e JOIN senses s ON s.entry_id=e.id JOIN synsets y ON y.id=s.synset_id
WHERE e.language='en' AND e.lemma_key=?1
ORDER BY s.sense_order, e.id, s.id LIMIT ?2";

const FORMS: &str = "
SELECT s.id, y.pos, y.definition, y.source_id, e.id, e.lemma
FROM forms f JOIN entries e ON e.id=f.entry_id
JOIN senses s ON s.entry_id=e.id JOIN synsets y ON y.id=s.synset_id
WHERE f.form_key=?1 AND e.language='en' AND e.lemma_key<>?1
ORDER BY e.lemma_key, s.sense_order, e.id, s.id LIMIT ?2";

const PREFIX: &str = "
SELECT s.id, y.pos, y.definition, y.source_id, e.id, e.lemma
FROM entries e JOIN senses s ON s.entry_id=e.id JOIN synsets y ON y.id=s.synset_id
WHERE e.language='en' AND e.lemma_key>?1 AND e.lemma_key<?2
AND NOT EXISTS (SELECT 1 FROM forms f WHERE f.form_key=?1 AND f.entry_id=e.id)
ORDER BY e.lemma_key, s.sense_order, e.id, s.id LIMIT ?3";

const PREFIX_TAIL: &str = "
SELECT s.id, y.pos, y.definition, y.source_id, e.id, e.lemma
FROM entries e JOIN senses s ON s.entry_id=e.id JOIN synsets y ON y.id=s.synset_id
WHERE e.language='en' AND e.lemma_key>?1
AND NOT EXISTS (SELECT 1 FROM forms f WHERE f.form_key=?1 AND f.entry_id=e.id)
ORDER BY e.lemma_key, s.sense_order, e.id, s.id LIMIT ?2";

macro_rules! senses_query {
    ($predicate:literal) => {
        concat!(
            "SELECT s.id, y.pos, y.definition, y.source_id, e.id,
             (SELECT json_group_array(d.text ORDER BY d.seq) FROM additional_definitions d WHERE d.synset_id=y.id),
             (SELECT json_group_array(x.text ORDER BY x.seq) FROM sense_examples x WHERE x.sense_id=s.id),
             (SELECT json_group_array(x.text ORDER BY x.seq) FROM examples x WHERE x.synset_id=y.id),
             (SELECT json_group_array(DISTINCT other.lemma ORDER BY other.lemma)
              FROM senses sibling JOIN entries other ON other.id=sibling.entry_id
              WHERE sibling.synset_id=y.id AND other.language=e.language AND other.lemma_key<>e.lemma_key)
             FROM senses s JOIN synsets y ON y.id=s.synset_id JOIN entries e ON e.id=s.entry_id
             WHERE ", $predicate, " ORDER BY s.sense_order, s.id"
        )
    };
}

const ENTRY_SENSES: &str = senses_query!("s.entry_id=?1");
const ONE_SENSE: &str = senses_query!("s.id=?1");

#[cfg(test)]
mod tests {
    use rusqlite::{ErrorCode, MAIN_DB};

    use super::*;

    const SCHEMA: &str = include_str!("../../../data/migrations/001-dictionary.sql");

    #[test]
    fn database_open_errors_and_read_only_mode() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("dictionary.sqlite");
        assert!(matches!(
            SqliteDictionary::open(&path),
            Err(DictionaryError::MissingDatabase(_))
        ));
        assert!(!path.exists());

        let bad = temp.path().join("corrupt.sqlite");
        std::fs::write(&bad, "not a SQLite file".repeat(10)).unwrap();
        assert!(matches!(
            SqliteDictionary::open(&bad),
            Err(DictionaryError::Corrupt)
        ));

        let writer = Connection::open(&path).unwrap();
        assert!(matches!(
            SqliteDictionary::open(&path),
            Err(DictionaryError::IncompatibleSchema { .. })
        ));
        writer.execute_batch(SCHEMA).unwrap();
        writer.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(
            SqliteDictionary::open(&path),
            Err(DictionaryError::IncompatibleSchema { version: 99, .. })
        ));
        writer
            .pragma_update(None, "user_version", SCHEMA_VERSION)
            .unwrap();
        let db = SqliteDictionary::open(&path).unwrap();
        assert!(db.connection.is_readonly(MAIN_DB).unwrap());
        let error = db
            .connection
            .execute_batch("DELETE FROM entries")
            .unwrap_err();
        assert_eq!(error.sqlite_error_code(), Some(ErrorCode::ReadOnly));
    }

    #[test]
    fn lookup_plans_use_indexes_and_cap_prefix_hits() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(SCHEMA).unwrap();
        connection.execute_batch("
            INSERT INTO sources VALUES ('fixture','Synthetic','1','en','WN-LMF','CC0','test','test',
                '0000000000000000000000000000000000000000000000000000000000000000','test');
            INSERT INTO synsets VALUES ('fixture:common','fixture','n','Synthetic');
            WITH RECURSIVE numbers(n) AS (VALUES(0) UNION ALL SELECT n+1 FROM numbers WHERE n<199)
                INSERT INTO entries SELECT printf('fixture:%03d',n), 'fixture', printf('word%03d',n),
                    printf('word%03d',n), 'en' FROM numbers;
            INSERT INTO senses SELECT id, id, 'fixture:common', 0 FROM entries;
            INSERT INTO forms SELECT lemma || 's', id FROM entries;
            ANALYZE;
        ").unwrap();
        for (sql, bindings, expected) in [
            (
                EXACT,
                vec!["word100", "30"],
                "entries_lemma (language=? AND lemma_key=?)",
            ),
            (
                FORMS,
                vec!["word100s", "30"],
                "SEARCH f USING PRIMARY KEY (form_key=?)",
            ),
            (
                PREFIX,
                vec!["wo", "wp", "30"],
                "entries_lemma (language=? AND lemma_key>? AND lemma_key<?)",
            ),
        ] {
            let mut statement = connection
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .unwrap();
            let details = statement
                .query_map(rusqlite::params_from_iter(bindings), |row| {
                    row.get::<_, String>(3)
                })
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            assert!(
                details.iter().any(|step| step.contains(expected)),
                "{details:?}"
            );
        }

        let dictionary = SqliteDictionary { connection };
        let options = SearchOptions {
            limit: usize::MAX,
            allow_prefix: true,
        };
        let hits = dictionary.search("wo", options).unwrap();
        assert_eq!(hits.len(), MAX_HITS);
        assert_eq!(hits[0].lemma, "word000");
        assert_eq!(hits[29].lemma, "word029");
        assert!(hits.iter().all(|hit| hit.kind == MatchKind::Prefix));
    }
}
