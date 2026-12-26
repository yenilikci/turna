# kervan

[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

Shows the state of many git repositories at once and which ones a package change reaches

## Install

Works on macOS. The code should work on Linux and Windows too, but nobody has tried it there yet.

There is no release yet, so build it from source with [rustup](https://rustup.rs) and git:

```sh
git clone https://github.com/yenilikci/kervan
cargo install --locked --path kervan
```

## Usage

kervan looks for git repositories in a folder and below it. It only reads: it never changes a repository, and it never uses the network.

`status` shows every repository, then the dependencies between them that do not fit:

```console
$ kervan status ~/projects
REPOSITORY  BRANCH  FILES      REMOTE       LAST COMMIT  VERSION
app         main    2 changed  no upstream  2026-12-20   -
form        main    clean      in sync      2026-12-18   0.1.1
ui          main    clean      1 to push    2026-12-24   0.2.0

Ask for a version that is not the one in this folder:
  app   .  @acme/form  0.1.0, here 0.1.1
  form  .  @acme/ui    ^0.1.0, here 0.2.0
```

With many repositories, `kervan status --pending` (or `-p`) lists only those with changed files, or not in sync with their remote. The part about dependencies stays the same.

`impact` shows what a change of one package reaches, also through other packages:

```console
$ kervan impact ui ~/projects
@acme/ui 0.2.0 is in ui

Depend on it, in release order. One step can go out together:
  1.  @acme/form 0.1.1  form

Only use it, so there is nothing to release:
  app  .
```

Without a folder, both commands use the current one.

### Good to know

- Dependencies come from `package.json` files, and `catalog:` versions from `pnpm-workspace.yaml`. Repositories without these files only get their git state.
- "Here" is the version in your checkout, on the branch that is checked out. It can differ from the one on npm.
- `REMOTE` compares with your last `git fetch`.
- The release order leaves out development dependencies: they do not reach the users of a package.
- Linked worktrees, submodules, hidden folders, and `node_modules` and `target` folders are not searched. A `package.json` in a `fixtures`, `templates` or `vendor` folder is ignored.
- If something cannot be read, kervan warns, shows the rest and exits with code 1.

## Development

Requires [rustup](https://rustup.rs). The toolchain version comes from `rust-toolchain.toml`.

```sh
cargo fmt --all
scripts/check.sh   # every check; it says what to install if a tool is missing
```

On Windows, run the script from Git Bash. See [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow.

## Security

Please report vulnerabilities privately, as described in [SECURITY.md](SECURITY.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
