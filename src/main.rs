//! Shows the state of many git repositories at once and which ones a package change reaches

mod repo;
mod report;

use std::io::{self, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::repo::Fleet;

/// Shows the state of many git repositories at once and which ones a package change reaches
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show the state of every repository and the dependencies that do not fit
    Status {
        /// Only list repositories with changed files, or not in sync with their remote
        #[arg(short, long)]
        pending: bool,
        /// Folder to look for repositories in
        #[arg(default_value = ".")]
        folder: PathBuf,
    },
    /// Show what a change of one package reaches, in release order
    Impact {
        /// Package name; `ui` also finds `@scope/ui`
        package: String,
        /// Folder to look for repositories in
        #[arg(default_value = ".")]
        folder: PathBuf,
    },
}

/// Errors this program reports to the user.
#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("cannot read {}: {source}", folder.display())]
    Folder { folder: PathBuf, source: io::Error },
    #[error("no git repository in {}", .0.display())]
    NoRepository(PathBuf),
    #[error("no repository here publishes a package named {0}")]
    UnknownPackage(String),
    #[error("{name} can be any of these, write the full name: {}", found.join(", "))]
    AmbiguousPackage { name: String, found: Vec<String> },
    #[error("cannot write the result: {0}")]
    Output(#[from] io::Error),
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {}", printable(&err.to_string()));
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<ExitCode, Error> {
    let (Command::Status { folder, .. } | Command::Impact { folder, .. }) = &command;
    let fleet = Fleet::read(folder).map_err(|source| Error::Folder {
        folder: folder.clone(),
        source,
    })?;
    for warning in &fleet.warnings {
        eprintln!("warning: {}", printable(warning));
    }
    if fleet.repos.is_empty() && !fleet.incomplete {
        return Err(Error::NoRepository(folder.clone()));
    }
    let text = match command {
        Command::Status { pending, .. } => report::status(&fleet, pending),
        Command::Impact { package, .. } => report::impact(&fleet, full_name(&fleet, &package)?),
    };
    match io::stdout().write_all(printable(&text).as_bytes()) {
        // The reader has what it wanted, as in `kervan status | head`.
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => {}
        result => result?,
    }
    Ok(if fleet.incomplete {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Finds the package by its full name, or by the part after the scope.
fn full_name<'a>(fleet: &'a Fleet, name: &str) -> Result<&'a str, Error> {
    if let Some(exact) = fleet.package_names().find(|full| *full == name) {
        return Ok(exact);
    }
    let found: Vec<_> = fleet
        .package_names()
        .filter(|full| full.split_once('/').is_some_and(|(_, short)| short == name))
        .collect();
    match found.as_slice() {
        [] => Err(Error::UnknownPackage(name.to_owned())),
        [one] => Ok(one),
        _ => Err(Error::AmbiguousPackage {
            name: name.to_owned(),
            found: found.into_iter().map(str::to_owned).collect(),
        }),
    }
}

/// Drops control characters: names come from the repositories, and an escape
/// sequence in one of them could rewrite the terminal.
fn printable(text: &str) -> String {
    text.chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_definition_is_valid() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }

    #[test]
    fn escape_sequences_are_not_printed() {
        assert_eq!(printable("a\u{1b}[2Jb\n"), "a[2Jb\n");
    }
}
