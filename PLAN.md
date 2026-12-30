# Plan

Goal: snapshot a Mac, then verify a backup or restore of it, and be able to
trust a clean result.

Status: phase 1 in progress. Findings are from 2026-12-30, on macOS with Rust 1.100.

## 1. Rust 2024 edition

A trial migration of both crates with `cargo fix --edition` compiled, and all
unit and integration tests passed. The one failure was the `update` doctest,
which needs `Box<dyn Error>`.

- [x] Add a `[workspace]` with `weave`, so one command tests everything.
- [x] Remove `naming/` (unused) and `benches/hash.rs` (did not build).
- [ ] Move to edition 2024 and set `rust-version`.
- [ ] Run rustfmt as its own commit, then clear the clippy errors and warnings.
- [ ] Replace old dependencies:
  - `structopt` with `clap` derive, and `tempdir` with `tempfile`
  - `lazy_static`, `num_cpus` and `crossbeam::scope` with `std`
  - drop `regex` from the root crate, which does not use it
  - `openssl` with a pure Rust SHA-1, if its speed holds up
  - update `rusqlite`, `thiserror`, `zstd` and the rest
- [ ] Replace the Travis config with GitHub Actions on Linux and macOS.

## 2. Tests and correctness bugs

Today there are two unit tests (escaping) and a doctest in the root crate;
`tests/surefiles.rs` is commented out. Scan, update and compare have no real
coverage.

- [ ] Make `compare_trees` return or emit structured differences, with printing
  as a separate step. Nearly every test below depends on this.
- [ ] Add end-to-end tests: scan, change something, check, update, signoff.
- [ ] Add unit tests for `HashCombiner`, format round trips and odd filenames.

Bugs to fix, each with a test. All were reproduced except the last two, which
come from reading the code.

- [ ] **Sort order mismatch.** Files are sorted by raw name but compared by
  escaped name. With `a b` and `a-b`, deleting `a b` also reports `a-b` as both
  added and deleted. `update` uses the same comparison, and needlessly rehashed
  the unchanged file in the same test. Cover `a b` with `a!b` as well.
  Existing surefiles are in raw order, so compare unescaped names.
- [ ] **`update` can keep a stale hash.** `ctime` is stored in whole seconds, so
  a file rewritten in the same second as its last scan looks unchanged. Later
  updates keep the wrong hash too, until the file changes again.
  - Store the nanoseconds as a separate attribute, so older surefiles still work.
  - When either side lacks them, don't reuse a hash whose `ctime` is in or after
    the second the earlier scan started.
  - Snapshots don't remove this: a file can change just after the snapshot, in
    the same second as its recorded `ctime`.
- [ ] **`check` always exits 0**, even when a hash differs.
- [ ] **Unreadable files are not reported as unverified.** Two unreadable files
  gave open errors during the scan, but one generic `Missing attribute: sha1`
  in the report. List each file, and exit nonzero.
- [ ] **Unreadable directories look empty.** Only the log says otherwise. If one is
  unreadable in both scans, `check` reports nothing. If only in the second, its
  contents show as deleted. Mark the directory in the surefile, and report it
  as unverified. Do the same for entries that can't be listed or statted.
- [ ] **Added or removed attributes are reported once per run**, with no
  filename. This must be fixed before adding xattrs.
- [ ] **`=` in the `-d` path breaks hashing.** The path is unescaped although it
  was never escaped, so files get no hash.
- [ ] **The surefile shows up in its own scan.** A store inside the tree records
  the temp file `2sure.0`, so the next check always shows differences.
- [ ] **Write errors at close are dropped.** Buffered and compressed writers are
  dropped without checking the final flush, so a full disk could leave a
  truncated surefile that looks successful.
- [ ] **Malformed surefiles panic** instead of returning an error.

## 3. Check options and reports

- [ ] **Quick check**: `check --no-hash` compares permissions, ownership, size,
  times and other metadata without reading file contents. The report must say
  that contents were not verified, and not list every hash as missing.
- [ ] **Compare two surefiles**: `rsure compare SOURCE DEST`, reading no files
  from either tree. The destination runs `rsure update`, which hashes only new or
  changed files, and then compares its surefile with the source's.
  - Default to the latest revision of each, with a way to pick others.
  - Print the directory, revision name and scan time of both sides.
  - Share options, report format and exit status with `check`.
  - Report files with no hash on either side as unverified.
  - Document the limit: `update` trusts `ino` and `ctime`, so it cannot see data
    that went bad on disk after it was hashed. The destination still needs an
    occasional full `scan`.
- [ ] **Choosing what to compare.** `--ignore` already takes exact attribute
  names. Add groups (`owner`, `perm`, `times`, `xattr`), wildcards for xattr
  names, and `--only` as the opposite, all for `check`, `signoff` and `compare`.
- [ ] **Show old and new values**, with modes in octal and names unescaped.
- [ ] **Summary** at the end: counts per kind of difference, plus files that
  could not be verified.
- [ ] **Collapse repetition.** When a whole subtree differs in the same way, such
  as `uid 501 -> 502`, print one line with a count. `--verbose` lists all.
- [ ] **Machine-readable output** (JSON lines) for filtering large results.

Ignored or collapsed differences still get counted in the summary, so a short
report can't be mistaken for a clean one.

## 4. macOS metadata

A test changing an xattr, resource fork, file flag, ACL, sub-second mtime and
directory mtime reported no differences at all.

- [ ] **Extended attributes**, on files, directories and symlinks, without
  following links. Store one attribute per xattr, so a report can say which one
  changed. Values whose escaped form is at most 64 characters go in directly;
  larger ones are stored as size and hash. Mark which form was used.
- [ ] Hash large values in the parallel hashing pass, and reuse the hash on
  update when `ino` and `ctime` match. A quick check compares only their size.
- [ ] **Resource forks** need no separate work: macOS exposes them as the xattr
  `com.apple.ResourceFork`. They are rare but can be large: a partial scan of
  `/Applications` found 7, up to 1.5 MiB, and `/Library` had 8, up to 0.9 MiB.
  About 80% of all xattrs seen were 64 bytes or less.
- [ ] **Default ignore list** for xattrs the system manages. Start with
  `com.apple.provenance`, which was by far the most common in `/Applications`,
  then test `quarantine`, `macl` and `lastuseddate` against a real restore.
- [ ] **File flags** (`st_flags`), masked to those a backup should preserve.
- [ ] **ACLs.** Decide after xattrs work.
- [ ] **Nanosecond mtime**, with a tolerance for backups that store less.
- [ ] **Device numbers** are decoded with the Linux layout. Use `libc::major`
  and `libc::minor`.
- [ ] Record what each scan captured as a tag on the revision, so an older
  surefile gives one notice rather than a difference on every file.

## 5. Exclusions

- [ ] `--exclude PATTERN` and `--exclude-from FILE`, with gitignore-style rules.
- [ ] Store the rules with the revision, so `check` applies the same ones.
- [ ] Prune excluded directories during the walk, and always skip rsure's files.
- [ ] A macOS preset: caches, Trash, Spotlight and FSEvents data.
- [ ] Consider honoring Time Machine's exclusion xattr and `CACHEDIR.TAG`.

## 6. Snapshot the Mac and verify a backup

- [ ] **Leave atimes alone** by calling `setiopolicy_np` at startup with
  `IOPOL_TYPE_VFS_ATIME_UPDATES` off, for the whole process. In a test on APFS,
  reading a file or listing a directory updated an atime older than its mtime by
  default, and did not with the policy set. Small, and can be done early.
- [ ] Never hash cloud-only files (`SF_DATALESS`), since reading one can download
  it. Record them as not hashed, and also turn off
  `IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES` as a safeguard.
- [ ] Document Full Disk Access, and end with a count of unreadable paths.
- [ ] **Optional: scan a temporary APFS snapshot**, so files don't change
  mid-scan. Try it first as a wrapper script: `tmutil localsnapshot`,
  `mount_apfs -s`, update, unmount, delete only the snapshot it created. Check
  what privileges it needs, that it cleans up after a failure, and that `ino` and
  `ctime` match the live volume so hashes are still reused.
- [ ] Warn when a volume is mounted `noowners`, as external disks often are,
  since the uid and gid it reports are not meaningful.
- [ ] Start with the home directory. For `/`, first check that the data volume
  isn't walked twice through `/System/Volumes/Data`: `stat` gives both the same
  device number here, so the one-filesystem rule may not prevent it.
- [ ] Measure time, memory and store size on a full home directory, including
  the external `diff` step in `update`.
- [ ] Verify a real restore, and tune the ignore lists from the results.

Done when a restored home directory checks clean, and a deliberately changed
byte, xattr or permission is reported by name with a nonzero exit.

## Open questions

- Which backup tool and destination filesystem? This decides which metadata can
  survive, and so what should count as a difference.
- Is Linux still a target? The plan assumes it is.
- Should the hash move from SHA-1 to SHA-256 or BLAKE3? SHA-1 is adequate for
  accidental corruption but not tampering. The plan keeps it for now.
