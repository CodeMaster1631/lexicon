use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::DictionaryError;

/// Find the same dictionary for the runner and desktop app independent of their working directory.
pub fn dictionary_path() -> Result<PathBuf, DictionaryError> {
    if let Some(path) = env::var_os("LEXICON_DATABASE") {
        let path = PathBuf::from(path);
        return if path.is_absolute() {
            Ok(path)
        } else {
            Err(DictionaryError::InvalidDatabasePath)
        };
    }

    let user_data = absolute_env("XDG_DATA_HOME")
        .or_else(|| absolute_env("HOME").map(|home| home.join(".local/share")));
    let data_dirs = env::var_os("XDG_DATA_DIRS")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| OsString::from("/usr/local/share:/usr/share"));
    let paths = candidates(user_data.as_deref(), &data_dirs);
    for path in &paths {
        match path.metadata() {
            Ok(_) => return Ok(path.clone()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(DictionaryError::Io(error)),
        }
    }
    let expected = paths
        .into_iter()
        .next()
        .unwrap_or_else(|| PathBuf::from("/usr/share/lexicon/dictionary.sqlite"));
    Err(DictionaryError::MissingDatabase(expected))
}

fn absolute_env(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

fn candidates(user_data: Option<&Path>, data_dirs: &OsStr) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(base) = user_data {
        paths.push(base.join("lexicon/dictionaries/dictionary.sqlite"));
        paths.push(base.join("lexicon/dictionary.sqlite"));
    }
    paths.extend(
        env::split_paths(data_dirs)
            .filter(|path| path.is_absolute())
            .map(|base| base.join("lexicon/dictionary.sqlite")),
    );
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_absolute_xdg_locations_in_preference_order() {
        assert_eq!(
            candidates(
                Some(Path::new("/user data")),
                OsStr::new("/opt/share:relative::/usr/share")
            ),
            [
                PathBuf::from("/user data/lexicon/dictionaries/dictionary.sqlite"),
                PathBuf::from("/user data/lexicon/dictionary.sqlite"),
                PathBuf::from("/opt/share/lexicon/dictionary.sqlite"),
                PathBuf::from("/usr/share/lexicon/dictionary.sqlite"),
            ]
        );
    }
}
