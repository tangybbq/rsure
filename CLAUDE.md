# rsure

File integrity tool. It scans a directory tree, records attributes and a
SHA-1 per regular file in a "surefile", and later compares a tree against
that record. The main use is verifying that a backup restored correctly.

See `PLAN.md` for current work and known bugs.

## Commands

```shell
cargo build --release           # debug builds hash slowly
cargo test                      # root crate only
(cd weave && cargo test)        # weave has its own tests; run both
cargo clippy --all-targets
```

- There is no `[workspace]`, so root commands never run weave's tests, even
  with `--workspace`. Weave builds into its own `weave/target`.
- The doctest for `rsure::update` scans the repo and leaves `2sure.dat.gz` in
  the repo root. Delete it, and don't commit it.
- `benches/hash.rs` needs nightly and uses removed APIs. It does not build.
- Building needs OpenSSL (Homebrew `openssl@3` on macOS) and links the system
  SQLite. Updating a surefile runs the external `diff` command.
- Weave tests also compare against `sccs` (package `cssc`) if it is installed.
  `NO_SCCS=1` turns that off.

Trying the binary, with the store kept outside the scanned tree:

```shell
rsure -d TREE -f STORE/name.dat.gz scan     # also: update, check, signoff, show, list
```

Global options (`-d`, `-f`, `--tag`, `-v`) go before the subcommand.
`RSURE_KEEP=1` keeps temp files, and `RUST_LOG` controls logging.

## Layout

- `src/main.rs`: CLI.
- `src/lib.rs`: `update()`, the pipeline behind both scan and update.
- `src/node.rs`: `SureNode`, and reading and writing the text format.
- `src/node/fs.rs`: filesystem walk. `src/surefs.rs`: file metadata to attributes.
- `src/node/hashes.rs`: `HashCombiner` (reuses old hashes), `HashUpdater`
  (parallel hashing into a temp SQLite DB), `HashMerger`.
- `src/node/compare.rs`: tree comparison, printing straight to stdout.
- `src/store.rs`, `src/store/weave.rs`: `Store` trait and its only implementation.
- `weave/`: separately published crate storing many revisions in one file,
  SCCS style.
- `naming/`: older standalone crate that nothing here uses.

## How it works

Trees are streams of `SureNode`, never held in memory whole. Each directory is
`Enter`, its subdirectories, `Sep`, its other entries, `Leave`. The root is
named `__root__`. One node is one line of text:

```
d__root__ [gid 20 kind dir perm 493 uid 501 ]
ffile=20name [ctime ... ino ... kind file mtime ... sha1 ... size ... uid ... ]
```

- Names and link targets are escaped (`src/escape.rs`): bytes outside `!`..`~`,
  plus `=`, `[` and `]`, become `=xx`. Attribute values must not contain spaces.
- Attributes are a sorted string map, so output is deterministic. Keep it so:
  weave deltas are line diffs.
- `HashCombiner` and `compare_trees` are merge walks. Both inputs must be
  sorted in the same order that the walk compares names in.
- An update reuses a hash only when `ino` and `ctime` both match. Comparison
  always ignores those two, since a restore changes them.
- The scan stays on the root's filesystem. Mount points appear as empty
  directories.
- Unreadable files and directories are logged, and the scan continues.

Existing surefiles must remain readable. Treat changes to the format, the
escaping or the sort order as compatibility changes.

## Conventions

- Commit work at logical stopping points without asking first, leaving the tree
  clean. David reviews the commits, not uncommitted changes.
- Amending or rebasing commits that haven't been pushed is fine. Never rewrite
  pushed commits.
- Commit subjects for the weave crate use a `weave:` prefix.
- Test against small synthetic trees in a temp directory, not real user data.
