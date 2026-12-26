# Contributing

Thanks for your interest in turna.

## Before you start

- For a bug, open an issue with steps to reproduce.
- For a larger change, open an issue first so we can agree on the approach.
- Security issues go through [SECURITY.md](SECURITY.md), never public issues.

## Workflow

1. Fork the repository and create a branch from `main`.
2. Make your change, with tests for new behaviour. Add a line under `Unreleased` in `CHANGELOG.md` for a change users notice.
3. Run the checks:

   ```sh
   cargo fmt --all
   scripts/check.sh   # every check; it says what to install if a tool is missing
   ```

4. Commit with [Conventional Commits](https://www.conventionalcommits.org/): `feat: ...`, `fix: ...`, `docs: ...`, `chore: ...`. Mark a breaking change with `!`, for example `feat!: ...`.
5. Open a pull request and fill in the template.

## Code rules

- No `unsafe` code; the crate forbids it.
- No `unwrap`, `expect` or `panic!` outside tests. Return errors instead.
- Public items need doc comments, with `# Errors` and `# Panics` sections where they apply, and examples that use `?`, not `unwrap`.
- A new dependency must have a licence that `deny.toml` allows. Prefer `default-features = false`.

By contributing, you agree that your work is licensed under the project's licence (MIT OR Apache-2.0) and that you follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## For maintainers

One-time setup. Delete the checklists below once they are done.

### Releasing

1. Bump `version` in `Cargo.toml` and run `cargo build` to update `Cargo.lock`.
2. In `CHANGELOG.md`, move the `Unreleased` entries under a heading for the new version.
3. Commit, merge to `main`, then tag that commit: `git tag v0.2.0 && git push origin v0.2.0`.
4. Create the GitHub release: `gh release create v0.2.0 --generate-notes`.
5. Publish to crates.io: `cargo publish --locked`. A published version cannot be changed or deleted.

### Before the repository goes public

- [ ] In Settings, turn on secret scanning, push protection, private vulnerability reporting and Dependabot alerts. SECURITY.md and the issue forms link to the private reporting form.
- [ ] Protect `main`: require pull requests.
- [ ] Scan the history for secrets with [gitleaks](https://github.com/gitleaks/gitleaks) (`gitleaks git`) and check it for personal data.
- [ ] Check that commits use your GitHub `noreply` address: `git log --format='%ae%n%ce' | sort -u`.
