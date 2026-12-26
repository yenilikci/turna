# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-26

### Added

- `turna status`: git state and version of every repository, and the npm dependencies between them that do not fit. `--pending` lists only the repositories with changed files, or not in sync with their remote.
- `turna impact`: the packages that a change of one package reaches, in release order.
