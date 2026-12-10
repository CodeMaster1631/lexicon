use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lexicon_core::{EntryId, SenseId};
use tokio::process::Command;
use tokio::sync::Semaphore;
use zbus::fdo;

const TOKEN_TTL: Duration = Duration::from_secs(5);
const MAX_TOKENS: usize = 8;

pub(crate) struct Launcher {
    app: PathBuf,
    slots: Arc<Semaphore>,
    tokens: Mutex<HashMap<String, (String, Instant)>>,
}

impl Launcher {
    pub(crate) fn new(app: PathBuf) -> Self {
        Self {
            app,
            slots: Arc::new(Semaphore::new(4)),
            tokens: Mutex::default(),
        }
    }

    pub(crate) fn remember_token(&self, sender: &str, token: &str) {
        if token.is_empty()
            || token.len() > 1024
            || token.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return;
        }
        if let Ok(mut tokens) = self.tokens.lock() {
            tokens.retain(|_, (_, time)| time.elapsed() < TOKEN_TTL);
            if tokens.len() < MAX_TOKENS || tokens.contains_key(sender) {
                tokens.insert(sender.into(), (token.into(), Instant::now()));
            }
        }
    }

    pub(crate) fn take_token(&self, sender: &str) -> Option<String> {
        let (token, time) = self.tokens.lock().ok()?.remove(sender)?;
        (time.elapsed() < TOKEN_TTL).then_some(token)
    }

    pub(crate) fn open(
        &self,
        database: &Path,
        entry: &EntryId,
        sense: &SenseId,
        token: Option<String>,
    ) -> fdo::Result<()> {
        let slot = Arc::clone(&self.slots)
            .try_acquire_owned()
            .map_err(|_| fdo::Error::LimitsExceeded("Too many Lexicon windows are open".into()))?;
        let mut command = Command::new(&self.app);
        command
            .args(["--entry-id", entry.as_str(), "--sense-id", sense.as_str()])
            .env("LEXICON_DATABASE", database)
            .env_remove("XDG_ACTIVATION_TOKEN");
        if let Some(token) = token {
            command.env("XDG_ACTIVATION_TOKEN", token);
        }
        let mut child = command.spawn().map_err(|error| {
            eprintln!("Could not open Lexicon: {error}");
            fdo::Error::Failed("Could not open Lexicon".into())
        })?;
        tokio::spawn(async move {
            let _slot = slot;
            match child.wait().await {
                Ok(status) if status.success() => {}
                Ok(status) => eprintln!("Lexicon exited with {status}"),
                Err(error) => eprintln!("Could not wait for Lexicon: {error}"),
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_tokens_are_one_shot_and_bound_to_the_sender() {
        let launcher = Launcher::new("/test/lexicon".into());
        launcher.remember_token(":1.2", "token");
        launcher.remember_token(":1.3", "fake\ntoken");
        assert_eq!(launcher.take_token(":1.3"), None);
        assert_eq!(launcher.take_token(":1.2").as_deref(), Some("token"));
        assert_eq!(launcher.take_token(":1.2"), None);
    }
}
