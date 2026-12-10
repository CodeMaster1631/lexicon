mod schema;
mod wordnet;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use lexicon_core::SqliteDictionary;
use rusqlite::Connection;
use tempfile::NamedTempFile;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Parser)]
#[command(version, about = "Build and check the offline Lexicon dictionary")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Import the pinned Open English WordNet 2025 XML gzip archive.
    Import {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        output: PathBuf,
        /// Atomically replace an existing Lexicon dictionary file.
        #[arg(long)]
        replace: bool,
    },
    /// Run SQLite integrity and foreign-key checks on a built dictionary.
    Check {
        #[arg(long)]
        database: PathBuf,
    },
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Import {
            input,
            output,
            replace,
        } => wordnet::source_spec()
            .and_then(|source| import(&input, &output, replace, &source))
            .and_then(|()| schema::print_statistics(&output)),
        Command::Check { database } => {
            schema::check(&database).and_then(|()| schema::print_statistics(&database))
        }
    };
    if let Err(error) = result {
        eprintln!("lexicon-import: {error}");
        return ExitCode::FAILURE;
    }
    println!("SQLite integrity and foreign-key checks passed.");
    ExitCode::SUCCESS
}

fn import(input: &Path, output: &Path, replace: bool, source: &wordnet::SourceSpec) -> Result<()> {
    let replace_existing = match output.symlink_metadata() {
        Ok(metadata) if replace && metadata.is_file() => {
            SqliteDictionary::open(output)?;
            true
        }
        Ok(_) => return Err("Output already exists; only an existing Lexicon database can be replaced with --replace".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    let xml = wordnet::verified_xml(input, source)?;
    let doc = wordnet::parse(&xml)?;
    let lexicon = wordnet::lexicon(&doc, source)?;
    let directory = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let temporary = NamedTempFile::new_in(directory)?;
    let mut conn = Connection::open(temporary.path())?;
    schema::populate(&mut conn, lexicon, source)?;
    drop(conn);
    temporary.as_file().sync_all()?;
    if replace_existing {
        SqliteDictionary::open(output)?;
        temporary.persist(output)?;
    } else {
        temporary.persist_noclobber(output)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
