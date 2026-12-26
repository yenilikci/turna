//! Finds git repositories and reads their state and their npm packages. Never writes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use serde_json::Value;
use yaml_rust2::{Yaml, YamlLoader};

/// Copies, test data and placeholders: their names or versions are not the real ones.
const SKIPPED_MANIFESTS: [&str; 4] = ["node_modules", "fixtures", "templates", "vendor"];

/// Every repository below one folder.
#[derive(Debug, Default)]
pub(crate) struct Fleet {
    pub(crate) repos: Vec<Repo>,
    /// Published package name to its place in `repos` and in `Repo::packages`.
    owners: BTreeMap<String, (usize, usize)>,
    pub(crate) warnings: Vec<String>,
    /// A folder or a repository could not be read, so the answer has a gap.
    pub(crate) incomplete: bool,
}

#[derive(Debug)]
pub(crate) struct Repo {
    pub(crate) name: String,
    pub(crate) git: GitState,
    pub(crate) packages: Vec<Package>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct GitState {
    pub(crate) branch: String,
    pub(crate) changes: usize,
    pub(crate) upstream: Upstream,
    /// Date of the last commit, or `None` before the first one.
    pub(crate) last_commit: Option<String>,
}

impl GitState {
    /// Has work that is only here, or only on the remote.
    pub(crate) fn is_pending(&self) -> bool {
        let in_sync = Upstream::Tracked {
            ahead: 0,
            behind: 0,
        };
        self.changes > 0 || self.upstream != in_sync
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) enum Upstream {
    #[default]
    None,
    /// The branch has an upstream, but the remote branch no longer exists.
    Gone,
    Tracked {
        ahead: usize,
        behind: usize,
    },
}

#[derive(Debug)]
pub(crate) struct Package {
    pub(crate) name: String,
    pub(crate) version: String,
    /// Folder inside the repository, `.` for its root.
    pub(crate) dir: String,
    /// Has a name and a version and is not private.
    pub(crate) published: bool,
    pub(crate) deps: Vec<Dep>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Dep {
    pub(crate) name: String,
    /// What the manifest asks for, with `catalog:` and `npm:` already resolved.
    pub(crate) spec: String,
    pub(crate) dev: bool,
}

/// Catalog name and package name to the version it stands for.
type Catalogs = BTreeMap<(String, String), String>;

impl Fleet {
    /// Reads every repository below `folder`.
    ///
    /// # Errors
    ///
    /// Fails if `folder` itself cannot be read.
    pub(crate) fn read(folder: &Path) -> io::Result<Self> {
        let folder = folder.canonicalize()?;
        let mut fleet = Self::default();
        let mut paths = Vec::new();
        fs::read_dir(&folder)?;
        fleet.find(&folder, &mut paths);
        paths.sort();

        let workers = thread::available_parallelism().map_or(4, usize::from);
        let size = paths.len().div_ceil(workers).max(1);
        let results: Vec<_> = thread::scope(|scope| {
            let handles: Vec<_> = paths
                .chunks(size)
                .map(|chunk| {
                    let folder = &folder;
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|path| read_repo(folder, path))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|handle| match handle.join() {
                    Ok(results) => results,
                    Err(panic) => std::panic::resume_unwind(panic),
                })
                .collect()
        });

        for (path, result) in paths.iter().zip(results) {
            match result {
                Ok((repo, warnings)) => {
                    fleet.warnings.extend(warnings);
                    fleet.repos.push(repo);
                }
                Err(message) => fleet.gap(path, &message),
            }
        }
        fleet.index();
        Ok(fleet)
    }

    /// The published package with this name, and its repository.
    pub(crate) fn package(&self, name: &str) -> Option<(&Repo, &Package)> {
        let &(repo, package) = self.owners.get(name)?;
        let repo = self.repos.get(repo)?;
        Some((repo, repo.packages.get(package)?))
    }

    /// Names of all published packages.
    pub(crate) fn package_names(&self) -> impl Iterator<Item = &str> {
        self.owners.keys().map(String::as_str)
    }

    fn gap(&mut self, path: &Path, message: &str) {
        self.incomplete = true;
        self.warnings
            .push(format!("cannot read {}: {message}", path.display()));
    }

    fn find(&mut self, folder: &Path, found: &mut Vec<PathBuf>) {
        let git = folder.join(".git");
        if git.is_dir() {
            found.push(folder.to_path_buf());
            return;
        }
        // A `.git` file marks a linked worktree or a submodule: a second copy of a repository.
        if git.is_file() {
            return;
        }
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(err) => return self.gap(folder, &err.to_string()),
        };
        for entry in entries {
            match entry.and_then(|entry| Ok((entry.file_type()?, entry))) {
                Ok((kind, entry)) => {
                    let name = entry.file_name();
                    let hidden = name.as_encoded_bytes().starts_with(b".");
                    if kind.is_dir() && !hidden && name != "node_modules" && name != "target" {
                        self.find(&entry.path(), found);
                    }
                }
                Err(err) => self.gap(folder, &err.to_string()),
            }
        }
    }

    fn index(&mut self) {
        let used: BTreeSet<&str> = self
            .repos
            .iter()
            .flat_map(|repo| &repo.packages)
            .flat_map(|package| &package.deps)
            .map(|dep| dep.name.as_str())
            .collect();
        let mut copies: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (r, repo) in self.repos.iter().enumerate() {
            for (p, package) in repo.packages.iter().enumerate() {
                if !package.published {
                    continue;
                }
                let Some(&(first, _)) = self.owners.get(&package.name) else {
                    self.owners.insert(package.name.clone(), (r, p));
                    continue;
                };
                // Copies that nothing depends on change no answer.
                if used.contains(package.name.as_str()) {
                    let first = self.repos.get(first).map_or("", |repo| &repo.name);
                    copies
                        .entry(&package.name)
                        .or_insert_with(|| vec![first])
                        .push(&repo.name);
                }
            }
        }
        for (name, repos) in copies {
            self.warnings.push(format!(
                "{name} is in several places, using the first: {}",
                repos.join(", ")
            ));
        }
    }
}

fn read_repo(folder: &Path, path: &Path) -> Result<(Repo, Vec<String>), String> {
    let relative = path.strip_prefix(folder).unwrap_or(path);
    let name = if relative.as_os_str().is_empty() {
        path.file_name().unwrap_or(path.as_os_str()).to_owned()
    } else {
        relative.as_os_str().to_owned()
    };
    let name = name.to_string_lossy().into_owned();

    let mut state = parse_status(&git(path, &["status", "--porcelain=v2", "--branch", "-z"])?);
    let commit = git(path, &["log", "-1", "--format=%cs"]);
    state.last_commit = commit.ok().map(|date| date.trim().to_owned());

    let mut warnings = Vec::new();
    let packages = read_packages(path, &name, &mut warnings)?;
    let repo = Repo {
        name,
        git: state,
        packages,
    };
    Ok((repo, warnings))
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        // Without the lock git does not refresh the index, so nothing in the repository changes.
        // `core.fsmonitor` can name a program, and a repository should not get to start one here.
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false", "-C"])
        .arg(repo)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .map_err(|err| format!("cannot run git: {err}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Reads `git status --porcelain=v2 --branch -z`.
fn parse_status(text: &str) -> GitState {
    let mut state = GitState::default();
    let mut records = text.split('\0').filter(|record| !record.is_empty());
    while let Some(record) = records.next() {
        if let Some(branch) = record.strip_prefix("# branch.head ") {
            branch.clone_into(&mut state.branch);
        } else if record.starts_with("# branch.upstream ") {
            state.upstream = Upstream::Gone;
        } else if let Some(counts) = record.strip_prefix("# branch.ab ") {
            let mut counts = counts
                .split(' ')
                .map(|count| count.trim_start_matches(['+', '-']).parse().unwrap_or(0));
            state.upstream = Upstream::Tracked {
                ahead: counts.next().unwrap_or(0),
                behind: counts.next().unwrap_or(0),
            };
        } else if !record.starts_with('#') {
            state.changes += 1;
            // A rename has its old path in a record of its own.
            if record.starts_with("2 ") {
                records.next();
            }
        }
    }
    state
}

fn read_packages(
    repo: &Path,
    repo_name: &str,
    warnings: &mut Vec<String>,
) -> Result<Vec<Package>, String> {
    let files = git(
        repo,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            "package.json",
            "*/package.json",
            "pnpm-workspace.yaml",
            "*/pnpm-workspace.yaml",
        ],
    )?;
    let mut manifests = Vec::new();
    let mut catalogs: BTreeMap<&str, Catalogs> = BTreeMap::new();
    // A set, because git lists a file in a merge conflict more than once.
    for file in files
        .split('\0')
        .filter(|f| !f.is_empty())
        .collect::<BTreeSet<_>>()
    {
        let (dir, base) = file.rsplit_once('/').unwrap_or((".", file));
        if dir.split('/').any(|part| SKIPPED_MANIFESTS.contains(&part)) {
            continue;
        }
        let text = match fs::read_to_string(repo.join(file)) {
            Ok(text) => text,
            // Deleted, but the deletion is not committed.
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => {
                warnings.push(format!("skipped {repo_name}/{file}: {err}"));
                continue;
            }
        };
        let parsed = if base == "package.json" {
            serde_json::from_str::<Value>(&text)
                .map(|json| manifests.push((dir, json)))
                .map_err(|err| err.to_string())
        } else {
            parse_catalogs(&text).map(|found| {
                catalogs.insert(dir, found);
            })
        };
        if let Err(err) = parsed {
            warnings.push(format!("skipped {repo_name}/{file}: {err}"));
        }
    }

    let packages = manifests.iter().map(|(dir, json)| {
        let catalog = catalogs
            .iter()
            .filter(|(root, _)| **root == "." || Path::new(dir).starts_with(Path::new(root)))
            .max_by_key(|(root, _)| if **root == "." { 0 } else { root.len() })
            .map(|(_, catalog)| catalog);
        parse_package(dir, json, catalog, &mut |message| {
            warnings.push(format!("{repo_name}/{dir}/package.json: {message}"));
        })
    });
    Ok(packages.collect())
}

fn parse_package(
    dir: &str,
    json: &Value,
    catalogs: Option<&Catalogs>,
    warn: &mut dyn FnMut(String),
) -> Package {
    let text = |key: &str| json[key].as_str().unwrap_or_default().to_owned();
    let (name, version) = (text("name"), text("version"));
    let published =
        !name.is_empty() && !version.is_empty() && json["private"].as_bool() != Some(true);
    let mut deps = Vec::new();
    for field in [
        "dependencies",
        "peerDependencies",
        "optionalDependencies",
        "devDependencies",
    ] {
        for (name, spec) in json[field].as_object().into_iter().flatten() {
            let Some(mut spec) = spec.as_str() else {
                continue;
            };
            if let Some(catalog) = spec.strip_prefix("catalog:") {
                let catalog = if catalog.is_empty() {
                    "default"
                } else {
                    catalog
                };
                let key = (catalog.to_owned(), name.clone());
                match catalogs.and_then(|catalogs| catalogs.get(&key)) {
                    Some(found) => spec = found,
                    None => {
                        warn(format!("{name} is not in the {catalog} catalog"));
                    }
                }
            }
            let alias = spec.strip_prefix("npm:").and_then(|s| s.rsplit_once('@'));
            let (name, spec) = match alias {
                Some((real, spec)) if !real.is_empty() => (real, spec),
                _ => (name.as_str(), spec),
            };
            deps.push(Dep {
                name: name.to_owned(),
                spec: spec.to_owned(),
                dev: field == "devDependencies",
            });
        }
    }
    Package {
        name,
        version,
        dir: dir.to_owned(),
        published,
        deps,
    }
}

/// Reads the `catalog` and `catalogs` keys of a `pnpm-workspace.yaml`.
fn parse_catalogs(text: &str) -> Result<Catalogs, String> {
    let docs = YamlLoader::load_from_str(text).map_err(|err| err.to_string())?;
    let mut found = Catalogs::new();
    let Some(doc) = docs.first() else {
        return Ok(found);
    };
    let mut add = |catalog: &str, entries: &Yaml| {
        for (name, spec) in entries.as_hash().into_iter().flatten() {
            let spec = match spec {
                Yaml::String(spec) | Yaml::Real(spec) => spec.clone(),
                Yaml::Integer(spec) => spec.to_string(),
                _ => continue,
            };
            if let Some(name) = name.as_str() {
                found.insert((catalog.to_owned(), name.to_owned()), spec);
            }
        }
    };
    add("default", &doc["catalog"]);
    for (catalog, entries) in doc["catalogs"].as_hash().into_iter().flatten() {
        if let Some(catalog) = catalog.as_str() {
            add(catalog, entries);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_counts_changes_and_reads_the_upstream() {
        let text = "# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0\
                    # branch.ab +2 -1\x001 .M N... 1 1 1 a a file\0\
                    2 R. N... 1 1 1 a a R100 new\0? old\0? extra\0";
        let state = parse_status(text);
        assert_eq!(state.branch, "main");
        assert_eq!(state.changes, 3, "the old name of a rename is not a change");
        assert_eq!(
            state.upstream,
            Upstream::Tracked {
                ahead: 2,
                behind: 1
            }
        );
    }

    #[test]
    fn status_tells_a_missing_upstream_from_a_gone_one() {
        assert_eq!(parse_status("# branch.head a\0").upstream, Upstream::None);
        let gone = parse_status("# branch.head a\0# branch.upstream origin/a\0");
        assert_eq!(gone.upstream, Upstream::Gone);
    }

    #[test]
    fn catalog_and_alias_specs_are_resolved() {
        let catalogs = parse_catalogs(
            "catalog:\n  '@x/ui': 1.2.0\ncatalogs:\n  next:\n    b: npm:@x/real@^2.0.0\n",
        )
        .unwrap();
        let json = serde_json::json!({
            "name": "app",
            "dependencies": {"@x/ui": "catalog:", "b": "catalog:next", "c": "catalog:"},
        });
        let mut warnings = Vec::new();
        let package = parse_package(".", &json, Some(&catalogs), &mut |w| warnings.push(w));
        let deps: Vec<_> = package
            .deps
            .iter()
            .map(|dep| (dep.name.as_str(), dep.spec.as_str()))
            .collect();
        assert_eq!(
            deps,
            [("@x/ui", "1.2.0"), ("@x/real", "^2.0.0"), ("c", "catalog:")]
        );
        assert_eq!(warnings, ["c is not in the default catalog"]);
        assert!(!package.published, "it has no version");
    }
}
