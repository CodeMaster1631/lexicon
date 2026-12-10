use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use clap::Parser;
use cxx_qt_lib::{
    QGuiApplication, QMap, QMapPair_QString_QVariant, QQmlApplicationEngine, QQuickStyle, QString,
    QVariant,
};
use cxx_qt_lib_extras::QApplication;
use lexicon_core::{
    DictionaryError, DictionaryStore, EntryId, SenseId, SqliteDictionary, dictionary_path,
};

#[derive(Parser)]
#[command(version, about = "Lexicon dictionary")]
struct Cli {
    #[arg(long, value_name = "ID", requires = "sense_id")]
    entry_id: Option<String>,
    #[arg(long, value_name = "ID", requires = "entry_id")]
    sense_id: Option<String>,
}

struct EntryPreview {
    title: String,
    definition: String,
    attribution: String,
}

fn entry_preview(entry_id: &str, sense_id: &str) -> Result<Option<EntryPreview>, DictionaryError> {
    let entry_id = EntryId::parse(entry_id)?;
    let sense_id = SenseId::parse(sense_id)?;
    let dictionary = SqliteDictionary::open(dictionary_path()?)?;
    let Some(entry) = dictionary.entry(&entry_id)? else {
        return Ok(None);
    };
    let Some(sense) = entry
        .senses
        .into_iter()
        .find(|sense| sense.preview.id == sense_id)
    else {
        return Ok(None);
    };
    let attribution = dictionary
        .source(&sense.preview.source_id)?
        .map(|source| format!("{} {} · {}", source.name, source.version, source.license))
        .unwrap_or_default();
    let mut definition = sense.preview.definition;
    for additional in sense.additional_definitions {
        definition.push_str("\n\n");
        definition.push_str(&additional);
    }
    Ok(Some(EntryPreview {
        title: format!("{} — {}", entry.lemma, sense.preview.part_of_speech.label()),
        definition,
        attribution,
    }))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut properties = QMap::<QMapPair_QString_QVariant>::default();
    if let (Some(entry_id), Some(sense_id)) = (cli.entry_id, cli.sense_id) {
        let view = match entry_preview(&entry_id, &sense_id) {
            Ok(Some(view)) => view,
            Ok(None) | Err(DictionaryError::InvalidId) => EntryPreview {
                title: "Entry unavailable".into(),
                definition: "This entry or sense is unavailable in the installed dictionary."
                    .into(),
                attribution: String::new(),
            },
            Err(error) => {
                eprintln!("Lexicon dictionary: {error}");
                EntryPreview {
                    title: "Dictionary unavailable".into(),
                    definition: "Lexicon could not open the dictionary.".into(),
                    attribution: String::new(),
                }
            }
        };
        for (key, value) in [
            ("entryTitle", view.title),
            ("entryDefinition", view.definition),
            ("entryAttribution", view.attribution),
        ] {
            properties.insert(key.into(), QVariant::from(&QString::from(value.as_str())));
        }
    }

    let mut app = QApplication::new();
    QGuiApplication::set_desktop_file_name(&"io.github.example.Lexicon".into());
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none()
        && std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| desktop == "KDE")
    {
        QQuickStyle::set_style(&"org.kde.desktop".into());
    }

    let mut engine = QQmlApplicationEngine::new();
    let failed = Arc::new(AtomicBool::new(false));
    let load_failed = Arc::clone(&failed);
    let mut engine = engine.pin_mut();
    let _load_handler = engine
        .as_mut()
        .on_object_creation_failed(move |_, _| load_failed.store(true, Ordering::Relaxed));
    engine.as_mut().set_initial_properties(&properties);
    engine.load(&"qrc:/qt/qml/io/github/example/Lexicon/src/qml/Main.qml".into());
    if failed.load(Ordering::Relaxed) {
        return ExitCode::FAILURE;
    }

    ExitCode::from(u8::try_from(app.pin_mut().exec()).unwrap_or(1))
}
