mod launch;
mod lookup;
mod match_mapper;

use std::path::PathBuf;

use lexicon_core::{DictionaryStore, SearchOptions, definition_term};
use zbus::{fdo, message::Header};

use launch::Launcher;
use lookup::Lookup;
use match_mapper::{MAX_RESULTS, RemoteMatch, parse_result_id, to_matches};

const SERVICE: &str = "io.github.example.Lexicon.Runner";
const OBJECT_PATH: &str = "/runner";

struct Runner {
    lookup: Lookup,
    launcher: Launcher,
}

#[zbus::interface(name = "org.kde.krunner1")]
impl Runner {
    #[zbus(name = "Match")]
    async fn match_query(&self, query: &str) -> Vec<RemoteMatch> {
        let Some(term) = definition_term(query).map(str::to_owned) else {
            return Vec::new();
        };
        let options = SearchOptions {
            limit: MAX_RESULTS,
            allow_prefix: true,
        };
        self.lookup
            .read(move |_, dictionary| dictionary.search(&term, options))
            .await
            .map(to_matches)
            .unwrap_or_default()
    }

    #[zbus(name = "Actions")]
    fn actions(&self) -> Vec<(String, String, String)> {
        Vec::new()
    }

    #[zbus(name = "Run")]
    async fn run(
        &self,
        match_id: &str,
        action_id: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        if !action_id.is_empty() {
            return Err(fdo::Error::InvalidArgs("Unknown Lexicon action".into()));
        }
        let (entry, sense) = parse_result_id(match_id)
            .ok_or_else(|| fdo::Error::InvalidArgs("Invalid Lexicon result ID".into()))?;
        let token = header
            .sender()
            .and_then(|sender| self.launcher.take_token(sender.as_str()));
        let (entry, sense, database) = self
            .lookup
            .read(move |path, dictionary| {
                let result = dictionary
                    .has_entry_sense(&entry, &sense)?
                    .then(|| (entry, sense, path.to_owned()));
                Ok(result)
            })
            .await
            .map_err(|_| fdo::Error::Failed("The Lexicon dictionary is unavailable".into()))?
            .ok_or_else(|| {
                fdo::Error::InvalidArgs("The Lexicon result is no longer available".into())
            })?;

        self.launcher.open(&database, &entry, &sense, token)
    }

    #[zbus(name = "SetActivationToken")]
    fn set_activation_token(&self, token: &str, #[zbus(header)] header: Header<'_>) {
        if let Some(sender) = header.sender() {
            self.launcher.remember_token(sender.as_str(), token);
        }
    }

    #[zbus(name = "Teardown")]
    fn teardown(&self) {}
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let app = match (args.next(), args.next(), args.next()) {
        (None, None, None) => std::env::current_exe()?.with_file_name("lexicon-app"),
        (Some(flag), Some(path), None) if flag == "--app" && PathBuf::from(&path).is_absolute() => {
            PathBuf::from(path)
        }
        _ => return Err("Usage: lexicon-runner [--app /absolute/path/to/lexicon]".into()),
    };
    let runner = Runner {
        lookup: Lookup::new(),
        launcher: Launcher::new(app),
    };
    let connection = zbus::connection::Builder::session()
        .serve_at(OBJECT_PATH, runner)
        .name(SERVICE)
        .build()
        .await?;
    eprintln!("Listening on {SERVICE} at {OBJECT_PATH}");
    connection.closed().await;
    Ok(())
}
