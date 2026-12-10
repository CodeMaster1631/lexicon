use std::io;
use std::path::PathBuf;

use rusqlite::ErrorCode;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DictionaryError {
    #[error("Lookup text is empty, too long, or contains a control character")]
    InvalidQuery,
    #[error("Invalid dictionary identifier")]
    InvalidId,
    #[error("Dictionary file is missing: {0}")]
    MissingDatabase(PathBuf),
    #[error("LEXICON_DATABASE must point to an absolute path")]
    InvalidDatabasePath,
    #[error(
        "Incompatible dictionary schema (application ID {application_id:#x}, version {version})"
    )]
    IncompatibleSchema { application_id: i64, version: i64 },
    #[error("The dictionary is busy or the operation timed out")]
    Busy,
    #[error("The dictionary is corrupt")]
    Corrupt,
    #[error("Could not access the dictionary")]
    Io(#[source] io::Error),
    #[error("SQLite could not access the dictionary")]
    DatabaseIo(#[source] rusqlite::Error),
    #[error("A dictionary database operation failed")]
    Database(#[source] rusqlite::Error),
}

impl From<rusqlite::Error> for DictionaryError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(
                ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked
                | ErrorCode::OperationInterrupted,
            ) => Self::Busy,
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::Corrupt,
            Some(
                ErrorCode::CannotOpen | ErrorCode::SystemIoFailure | ErrorCode::PermissionDenied,
            ) => Self::DatabaseIo(error),
            _ => Self::Database(error),
        }
    }
}
