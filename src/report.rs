//! Turns a `Fleet` into the text of each command.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use nodejs_semver::{Range, Version};

use crate::repo::{Fleet, GitState, Package, Repo, Upstream};

/// The `status` command: git state, versions and dependencies that do not fit.
/// With `pending`, the first table leaves out what is clean and in sync.
pub(crate) fn status(fleet: &Fleet, pending: bool) -> String {
    let mut rows = vec![
        [
            "REPOSITORY",
            "BRANCH",
            "FILES",
            "REMOTE",
            "LAST COMMIT",
            "VERSION",
        ]
        .map(str::to_owned)
        .to_vec(),
    ];
    for repo in &fleet.repos {
        if pending && !repo.git.is_pending() {
            continue;
        }
        rows.push(vec![
            repo.name.clone(),
            repo.git.branch.clone(),
            match repo.git.changes {
                0 => "clean".to_owned(),
                n => format!("{n} changed"),
            },
            remote(&repo.git),
            repo.git
                .last_commit
                .clone()
                .unwrap_or_else(|| "none".to_owned()),
            version(repo),
        ]);
    }
    let mut out = if rows.len() > 1 {
        table(&rows, "")
    } else {
        "Every repository is clean and in sync.\n".to_owned()
    };

    let (misfits, local) = dependency_problems(fleet);
    if !misfits.is_empty() {
        out.push_str("\nAsk for a version that is not the one in this folder:\n");
        out.push_str(&table(&misfits, "  "));
    }
    if !local.is_empty() {
        out.push_str("\nCome from a local copy, not from the registry:\n");
        out.push_str(&table(&local, "  "));
    }
    out
}

/// The `impact` command: what a change of `name` reaches.
pub(crate) fn impact(fleet: &Fleet, name: &str) -> String {
    let reached = reach(fleet, name);
    let (order, cycle) = release_order(fleet, &reached);
    let describe = |step: &str, name: &str| {
        fleet.package(name).map(|(repo, package)| {
            vec![
                step.to_owned(),
                format!("{name} {}", package.version),
                repo.name.clone(),
            ]
        })
    };

    let mut out = String::new();
    if let Some((repo, package)) = fleet.package(name) {
        let _ = writeln!(out, "{name} {} is in {}", package.version, repo.name);
    }
    let mut rows = Vec::new();
    for (step, names) in order.iter().enumerate() {
        for (i, name) in names.iter().enumerate() {
            let step = if i == 0 {
                format!("{}.", step + 1)
            } else {
                String::new()
            };
            rows.extend(describe(&step, name));
        }
    }
    if !rows.is_empty() {
        out.push_str("\nDepend on it, in release order. One step can go out together:\n");
        out.push_str(&table(&rows, "  "));
    }
    if !cycle.is_empty() {
        out.push_str("\nDepend on it and on each other, so they have no order:\n");
        let rows: Vec<_> = cycle.iter().filter_map(|name| describe("", name)).collect();
        out.push_str(&table(&rows, "  "));
    }

    let rows = users(fleet, name, &reached);
    if !rows.is_empty() {
        out.push_str("\nOnly use it, so there is nothing to release:\n");
        out.push_str(&table(&rows, "  "));
    }
    if reached.is_empty() && rows.is_empty() {
        out.push_str("\nNothing else in this folder uses it.\n");
    }
    out
}

fn remote(git: &GitState) -> String {
    match git.upstream {
        Upstream::None => "no upstream".to_owned(),
        Upstream::Gone => "upstream gone".to_owned(),
        Upstream::Tracked {
            ahead: 0,
            behind: 0,
        } => "in sync".to_owned(),
        Upstream::Tracked { ahead, behind: 0 } => format!("{ahead} to push"),
        Upstream::Tracked { ahead: 0, behind } => format!("{behind} to pull"),
        Upstream::Tracked { ahead, behind } => format!("{ahead} to push, {behind} to pull"),
    }
}

fn version(repo: &Repo) -> String {
    let published: Vec<_> = repo.packages.iter().filter(|p| p.published).collect();
    match published.as_slice() {
        [] => "-".to_owned(),
        [package] => package.version.clone(),
        many => format!("{} packages", many.len()),
    }
}

/// Rows for the dependencies that do not accept the version in this folder, and
/// for those that come from a local copy.
fn dependency_problems(fleet: &Fleet) -> (Vec<Vec<String>>, Vec<Vec<String>>) {
    let mut misfits = Vec::new();
    let mut local = Vec::new();
    for repo in &fleet.repos {
        // The same pin in several packages of a repository is one row.
        let mut places: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
        for package in &repo.packages {
            for dep in &package.deps {
                places
                    .entry((&dep.name, &dep.spec))
                    .or_default()
                    .insert(&package.dir);
            }
        }
        for ((name, spec), dirs) in places {
            let Some((owner, wanted)) = fleet.package(name) else {
                continue;
            };
            let dirs = dirs.into_iter().collect::<Vec<_>>().join(", ");
            let row = |last: String| vec![repo.name.clone(), dirs, name.to_owned(), last];
            // `workspace:` on a package of another repository means a copy of it lives here.
            let copied = spec.starts_with("workspace:") && owner.name != repo.name;
            if copied
                || ["file:", "link:", "portal:"]
                    .iter()
                    .any(|p| spec.starts_with(p))
            {
                local.push(row(spec.to_owned()));
            } else if !accepts(spec, &wanted.version) {
                misfits.push(row(format!("{spec}, here {}", wanted.version)));
            }
        }
    }
    (misfits, local)
}

/// Whether `spec` allows `version`. Tags such as `latest`, `workspace:` and
/// addresses are not ranges, so there is nothing to compare.
fn accepts(spec: &str, version: &str) -> bool {
    match (Range::parse(spec), Version::parse(version)) {
        (Ok(range), Ok(version)) => range.satisfies(&version),
        _ => true,
    }
}

fn depends_at_runtime(package: &Package, on: impl Fn(&str) -> bool) -> bool {
    package.deps.iter().any(|dep| !dep.dev && on(&dep.name))
}

/// Published packages that depend on `name`, also through other packages.
/// Development dependencies do not count: they do not reach the user.
fn reach<'a>(fleet: &'a Fleet, name: &str) -> BTreeSet<&'a str> {
    let mut reached = BTreeSet::new();
    loop {
        let more: Vec<_> = fleet
            .package_names()
            .filter(|other| *other != name && !reached.contains(other))
            .filter(|other| {
                fleet.package(other).is_some_and(|(_, package)| {
                    depends_at_runtime(package, |dep| dep == name || reached.contains(dep))
                })
            })
            .collect();
        if more.is_empty() {
            return reached;
        }
        reached.extend(more);
    }
}

/// Steps in which no package depends on one of a later step, and the packages
/// that are left because of a cycle.
fn release_order<'a>(
    fleet: &Fleet,
    reached: &BTreeSet<&'a str>,
) -> (Vec<Vec<&'a str>>, BTreeSet<&'a str>) {
    let mut left = reached.clone();
    let mut steps = Vec::new();
    loop {
        let step: Vec<_> = left
            .iter()
            .copied()
            .filter(|name| {
                fleet.package(name).is_some_and(|(_, package)| {
                    !depends_at_runtime(package, |dep| dep != *name && left.contains(dep))
                })
            })
            .collect();
        if step.is_empty() {
            return (steps, left);
        }
        left.retain(|name| !step.contains(name));
        steps.push(step);
    }
}

/// Repositories that use `name` or a package it reaches, but release none of them.
fn users(fleet: &Fleet, name: &str, reached: &BTreeSet<&str>) -> Vec<Vec<String>> {
    let hit = |other: &str| other == name || reached.contains(other);
    fleet
        .repos
        .iter()
        .filter(|repo| !repo.packages.iter().any(|p| p.published && hit(&p.name)))
        .filter_map(|repo| {
            let dirs: Vec<_> = repo
                .packages
                .iter()
                .filter(|package| package.deps.iter().any(|dep| hit(&dep.name)))
                .map(|package| package.dir.as_str())
                .collect();
            (!dirs.is_empty()).then(|| vec![repo.name.clone(), dirs.join(", ")])
        })
        .collect()
}

/// Left-aligned columns, two spaces apart.
fn table(rows: &[Vec<String>], indent: &str) -> String {
    let mut widths: Vec<usize> = Vec::new();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            let width = cell.chars().count();
            match widths.get_mut(i) {
                Some(widest) => *widest = width.max(*widest),
                None => widths.push(width),
            }
        }
    }
    let mut out = String::new();
    for row in rows {
        let mut line = indent.to_owned();
        for (cell, width) in row.iter().zip(&widths) {
            let _ = write!(line, "{cell:width$}  ");
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spec_is_read_the_way_npm_reads_it() {
        assert!(!accepts("0.1.0", "0.1.1"), "a bare version is exact");
        assert!(accepts("^0.1.0", "0.1.1"));
        assert!(!accepts("^0.1.0", "0.2.0"));
        assert!(accepts("^0.1.0 || >=0.2.0", "0.2.0"));
        for not_a_range in ["workspace:*", "latest", "github:a/b"] {
            assert!(accepts(not_a_range, "0.2.0"), "{not_a_range}");
        }
    }
}
