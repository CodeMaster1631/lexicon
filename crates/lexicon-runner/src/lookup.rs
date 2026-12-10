use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lexicon_core::{DictionaryError, SqliteDictionary, dictionary_path};
use tokio::sync::Semaphore;

const LOOKUP_BUDGET: Duration = Duration::from_millis(250);

pub(crate) struct Lookup {
    state: Arc<Mutex<State>>,
    slots: Arc<Semaphore>,
}

#[derive(Default)]
struct State {
    dictionary: Option<(PathBuf, SqliteDictionary)>,
    last_error: Option<Instant>,
}

impl Lookup {
    pub(crate) fn new() -> Self {
        Self {
            state: Arc::default(),
            slots: Arc::new(Semaphore::new(4)),
        }
    }

    pub(crate) async fn read<T, F>(&self, operation: F) -> Result<T, DictionaryError>
    where
        T: Send + 'static,
        F: FnOnce(&Path, &SqliteDictionary) -> Result<T, DictionaryError> + Send + 'static,
    {
        let deadline = Instant::now() + LOOKUP_BUDGET;
        let slot = Arc::clone(&self.slots)
            .try_acquire_owned()
            .map_err(|_| DictionaryError::Busy)?;
        let state = Arc::clone(&self.state);
        let task = tokio::task::spawn_blocking(move || {
            let _slot = slot;
            let mut state = state.lock().map_err(|_| DictionaryError::Busy)?;
            let result = state.read(deadline, operation);
            if let Err(error) = &result
                && !matches!(error, DictionaryError::InvalidQuery | DictionaryError::Busy)
                && state
                    .last_error
                    .is_none_or(|previous| previous.elapsed() >= Duration::from_secs(30))
            {
                eprintln!("Lexicon dictionary: {error}");
                state.last_error = Some(Instant::now());
            }
            result
        });
        tokio::time::timeout_at(deadline.into(), task)
            .await
            .map_err(|_| DictionaryError::Busy)?
            .map_err(|_| DictionaryError::Busy)?
    }
}

impl State {
    fn read<T>(
        &mut self,
        deadline: Instant,
        operation: impl FnOnce(&Path, &SqliteDictionary) -> Result<T, DictionaryError>,
    ) -> Result<T, DictionaryError> {
        if Instant::now() >= deadline {
            return Err(DictionaryError::Busy);
        }
        if self.dictionary.is_none() {
            let path = dictionary_path()?;
            let dictionary = SqliteDictionary::open(&path)?;
            self.dictionary = Some((path, dictionary));
        }
        let (path, dictionary) = self.dictionary.as_mut().ok_or(DictionaryError::Busy)?;
        dictionary.read_before(deadline, |dictionary| operation(path, dictionary))
    }
}
