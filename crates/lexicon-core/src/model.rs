use crate::DictionaryError;

macro_rules! dictionary_id {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            pub fn parse(id: impl Into<String>) -> Result<Self, DictionaryError> {
                let id = id.into();
                let valid = id.len() <= 512
                    && id.split_once(':').is_some_and(|(source, local)| {
                        !source.is_empty()
                            && source
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                            && !local.is_empty()
                            && !local
                                .chars()
                                .any(|c| c.is_control() || c.is_whitespace() || c == ':')
                    });
                if !valid {
                    return Err(DictionaryError::InvalidId);
                }
                Ok(Self(id))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

dictionary_id!(EntryId);
dictionary_id!(SenseId);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartOfSpeech {
    Noun,
    Verb,
    Adjective,
    Adverb,
    Other(String),
}

impl PartOfSpeech {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Noun => "noun",
            Self::Verb => "verb",
            Self::Adjective => "adjective",
            Self::Adverb => "adverb",
            Self::Other(_) => "other",
        }
    }
}

impl From<String> for PartOfSpeech {
    fn from(value: String) -> Self {
        match value.as_str() {
            "n" => Self::Noun,
            "v" => Self::Verb,
            "a" | "s" => Self::Adjective,
            "r" => Self::Adverb,
            _ => Self::Other(value),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    Exact,
    Inflected,
    Prefix,
}

impl MatchKind {
    pub(crate) fn score(self) -> f64 {
        match self {
            Self::Exact => 1.0,
            Self::Inflected => 0.90,
            Self::Prefix => 0.65,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SearchOptions {
    pub limit: usize,
    pub allow_prefix: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            limit: 30,
            allow_prefix: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pronunciation {
    pub text: String,
    pub variety: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: EntryId,
    pub lemma: String,
    pub language: String,
    pub pronunciations: Vec<Pronunciation>,
    pub senses: Vec<Sense>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SensePreview {
    pub id: SenseId,
    pub part_of_speech: PartOfSpeech,
    pub definition: String,
    pub source_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sense {
    pub preview: SensePreview,
    pub entry_id: EntryId,
    pub additional_definitions: Vec<String>,
    pub examples: Vec<String>,
    pub synonyms: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    pub entry_id: EntryId,
    pub lemma: String,
    pub kind: MatchKind,
    pub score: f64,
    pub preview_sense: SensePreview,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub license_url: String,
    pub url: String,
    pub sha256: String,
    pub attribution: String,
}
