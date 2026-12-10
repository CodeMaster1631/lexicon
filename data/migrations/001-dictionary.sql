PRAGMA application_id = 0x4C455849; -- LEXI
PRAGMA user_version = 1;

CREATE TABLE sources (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    language TEXT NOT NULL,
    format TEXT NOT NULL,
    license TEXT NOT NULL,
    license_url TEXT NOT NULL,
    url TEXT NOT NULL,
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
    attribution TEXT NOT NULL
) STRICT;

CREATE TABLE metadata (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE entries (
    id TEXT PRIMARY KEY NOT NULL,
    source_id TEXT NOT NULL REFERENCES sources(id),
    lemma TEXT NOT NULL CHECK (length(lemma) > 0),
    lemma_key TEXT NOT NULL CHECK (length(lemma_key) > 0),
    language TEXT NOT NULL
) STRICT;
CREATE INDEX entries_lemma ON entries(language, lemma_key, id);

CREATE TABLE synsets (
    id TEXT PRIMARY KEY NOT NULL,
    source_id TEXT NOT NULL REFERENCES sources(id),
    pos TEXT NOT NULL,
    definition TEXT NOT NULL CHECK (length(trim(definition)) > 0)
) STRICT;

CREATE TABLE additional_definitions (
    synset_id TEXT NOT NULL REFERENCES synsets(id),
    seq INTEGER NOT NULL,
    text TEXT NOT NULL CHECK (length(trim(text)) > 0),
    PRIMARY KEY (synset_id, seq)
) WITHOUT ROWID, STRICT;

CREATE TABLE senses (
    id TEXT PRIMARY KEY NOT NULL,
    entry_id TEXT NOT NULL REFERENCES entries(id),
    synset_id TEXT NOT NULL REFERENCES synsets(id),
    sense_order INTEGER NOT NULL CHECK (sense_order >= 0),
    UNIQUE(entry_id, sense_order)
) STRICT;
CREATE INDEX senses_entry ON senses(entry_id, sense_order, id);
CREATE INDEX senses_synset ON senses(synset_id, entry_id);

CREATE TABLE examples (
    synset_id TEXT NOT NULL REFERENCES synsets(id),
    seq INTEGER NOT NULL,
    text TEXT NOT NULL CHECK (length(trim(text)) > 0),
    PRIMARY KEY (synset_id, seq)
) WITHOUT ROWID, STRICT;

CREATE TABLE sense_examples (
    sense_id TEXT NOT NULL REFERENCES senses(id),
    seq INTEGER NOT NULL,
    text TEXT NOT NULL CHECK (length(trim(text)) > 0),
    PRIMARY KEY (sense_id, seq)
) WITHOUT ROWID, STRICT;

CREATE TABLE forms (
    form_key TEXT NOT NULL CHECK (length(form_key) > 0),
    entry_id TEXT NOT NULL REFERENCES entries(id),
    PRIMARY KEY (form_key, entry_id)
) WITHOUT ROWID, STRICT;

CREATE TABLE pronunciations (
    entry_id TEXT NOT NULL REFERENCES entries(id),
    seq INTEGER NOT NULL,
    text TEXT NOT NULL CHECK (length(trim(text)) > 0),
    variety TEXT,
    PRIMARY KEY (entry_id, seq)
) WITHOUT ROWID, STRICT;
