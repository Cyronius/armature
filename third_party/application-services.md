# Vendored application-services

`third_party/application-services/` is a copy of the parts of Mozilla's
[application-services](https://github.com/mozilla/application-services) that Firefox's mobile and desktop browsers use
for saved logins, credit cards and addresses (`logins`, `autofill`), bookmarks and history (`places`), and Firefox
Sync with a Mozilla account (`sync15`, `sync_manager`, `fxa-client`, `tabs`, `viaduct`), with the support crates they
need. Armature's profile data store is built on them (see `docs/armature/profile-data.md`). Armature builds against
this copy because the upstream manifests pin an older `rusqlite` than Servo, and two versions of SQLite's `-sys` crate
cannot be linked into one binary. This file records where the copy came from and every change Armature makes to it,
following the same rules as [the vendored Stylo](stylo.md).

## Upstream

| | |
|---|---|
| Upstream repository | https://github.com/mozilla/application-services |
| Imported revision | `98dd39c8720641ca4330edacbfa5ebb7c01365f4` ("Add `mobile-nss` to megazord-focus (#7878)", 2026-12-05) |
| Import commit | The Armature commit whose message has the trailer `Appservices-Import: 98dd39c8720641ca4330edacbfa5ebb7c01365f4` |

The import commit contains these upstream paths unmodified, taken with `git archive`: `LICENSE`, `monorepo-hacks/mozbuild`
and, under `components/`, `autofill`, `fxa-client`, `logins`, `places`, `sync15`, `sync_manager`, `tabs`, `viaduct`
and `support/{db-crypto,error,guid,interrupt,jwcrypto,metrics,payload,rate-limiter,rc_crypto,sql,text-table,tracing,types}`.
It leaves out each component's Kotlin and Swift bindings (the top-level `android/` and `ios/` directories), which
Armature never builds. So `git diff <import commit> -- third_party/application-services` always shows exactly what
Armature has changed.

## How Servo uses the copy

- The crates are path dependencies of Armature's profile data crate. `third_party/application-services` is in the
  workspace's `exclude` list, so the copy builds with its own manifests, unchanged except for the entries below.
- The crates use Mozilla's `nss-as` for cryptography, which links the system NSS (`libnss3`, `libnspr4`,
  `libnssutil3`) dynamically. The build needs `NSS_DIR` set to a directory whose `lib/` holds those libraries; on
  Linux that is a directory with `lib` linked to `/usr/lib`.
- Tidy, taplo and ruff already ignore `third_party/`, and `./mach fmt` formats only workspace members.

## Rules for changing the copy

The rules are those of [the vendored Stylo](stylo.md#rules-for-changing-the-copy), with `AA-NNN` (Armature
application-services) as the entry ID, `application-services:` as the commit subject prefix, and
`Appservices-Change: AA-NNN` as the trailer. Paths in *Files* lines are relative to
`third_party/application-services/`. `./mach test-tidy` checks the same things it checks for Stylo.

## Bringing in a newer upstream

1. Export Armature's changes: `git diff <import commit> HEAD -- third_party/application-services > /tmp/armature-as.diff`
2. Replace the copy with the same paths from the new revision, unmodified (`git archive <rev> <paths> | tar -x`), and
   delete the `android/` and `ios/` directories again. Add any newly needed support crate to the list above.
3. Update the *Imported revision* row and commit with the trailers
   `Appservices-Upstream: https://github.com/mozilla/application-services` and `Appservices-Import: <new rev>`.
4. Re-apply the changes (`git apply --3way /tmp/armature-as.diff`), dropping entries upstream has made unnecessary,
   and commit them with their `Appservices-Change` trailers.
5. Build, run the profile data tests and `./mach test-tidy`.

## Changes

Each entry has this form (the check reads the `### AA-NNN` headings and the `Files` lines):

```markdown
### AA-001: Short summary
- Files: `components/logins/Cargo.toml`
- Why: What the change enables or fixes.
- Upstream: Whether the change could go upstream, or why it is Armature-only.
```

### AA-001: Use Servo's SQLite (rusqlite 0.38)
- Files: `components/autofill/Cargo.toml`, `components/logins/Cargo.toml`, `components/places/Cargo.toml`, `components/support/guid/Cargo.toml`, `components/support/interrupt/Cargo.toml`, `components/support/rc_crypto/nss/nss_sys/Cargo.toml`, `components/support/sql/Cargo.toml`, `components/support/types/Cargo.toml`, `components/tabs/Cargo.toml`, `components/viaduct/Cargo.toml`
- Why: Upstream pins `rusqlite` 0.37 (`libsqlite3-sys` 0.35); Servo uses 0.38 (0.36). Both `-sys` crates link
  `sqlite3`, so only one can be in the build. 0.38 made reading `usize` and `u64` columns opt-in, so
  `sql-support` (which every store uses) also turns on rusqlite's `fallible_uint` feature. No code changes: the
  unit tests of sql-support, logins, places, autofill, sync15, sync_manager and fxa-client pass on it.
- Upstream: Would go upstream with their next rusqlite bump.

### AA-002: Link the system NSS when `NSS_DIR` is not set
- Files: `components/support/rc_crypto/nss/nss_build_common/src/lib.rs`
- Why: Upstream requires `NSS_DIR`, pointing at an NSS it builds itself. Linux distributions ship NSS, so without
  `NSS_DIR` the build script now asks `pkg-config` for the system NSS's library and header directories and links it
  dynamically. Servo's build then needs no extra setup on Linux.
- Upstream: Armature-only; upstream wants its pinned NSS on every platform.

### AA-003: Accept rusqlite 0.41
- Files: `components/autofill/Cargo.toml`, `components/logins/Cargo.toml`, `components/places/Cargo.toml`, `components/support/guid/Cargo.toml`, `components/support/interrupt/Cargo.toml`, `components/support/rc_crypto/nss/nss_sys/Cargo.toml`, `components/support/sql/Cargo.toml`, `components/support/sql/src/debug_tools.rs`, `components/support/types/Cargo.toml`, `components/tabs/Cargo.toml`, `components/viaduct/Cargo.toml`
- Why: `libsqlite3-sys` before 0.39 bundles a SQLite with CVE-2026-119375 (RUSTSEC-2026-0459), and the fix comes with
  rusqlite 0.41. The manifests accept rusqlite 0.38 to 0.41 (`libsqlite3-sys` 0.36 to 0.39), so the copy builds with
  whichever one Servo uses. rusqlite 0.41 turns a `ValueRef` into a `Value` only fallibly, so `sql-support`'s `dbg()`
  reads its argument with `Context::get`, which works with both.
- Upstream: Would go upstream with their next rusqlite bump.
