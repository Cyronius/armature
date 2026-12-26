# Vendored accesskit_consumer

`third_party/accesskit_consumer/` is a copy of the `accesskit_consumer` crate from
[AccessKit](https://github.com/AccessKit/accesskit), the library that gives the interface and the pages to screen
readers. Armature builds against this copy because release 0.35.0 stops the program when a window gets or loses the
system focus, and the release with the repair (0.39.0) needs a newer egui. This file follows the same rules as
[the vendored Stylo](stylo.md).

## Upstream

| | |
|---|---|
| Upstream repository | https://github.com/AccessKit/accesskit (the `consumer/` directory) |
| Imported release | `accesskit_consumer` 0.35.0 from crates.io, built from upstream commit `1bbcf100942bac96c2c3a4a91cb67b0b20201a24` |
| Import commit | The Armature commit whose message has the trailer `Accesskit-Import: 1bbcf100942bac96c2c3a4a91cb67b0b20201a24` |

The import commit contains the crates.io package unmodified (without the `.cargo-ok` marker and the
`Cargo.toml.orig` that `.gitignore` leaves out), and the license files of the same upstream commit. The other
AccessKit crates still come from crates.io, and `[patch.crates-io]` in the root `Cargo.toml` makes them use the copy.

**Remove the copy** when egui uses `accesskit_consumer` 0.39.0 or later.

## Rules for changing the copy

The rules are those of [the vendored Stylo](stylo.md#rules-for-changing-the-copy), with `AK-NNN` as the entry ID,
`accesskit:` as the commit subject prefix, and `Accesskit-Change: AK-NNN` as the trailer. Paths in *Files* lines are
relative to `third_party/accesskit_consumer/`.

## Armature changes

### AK-001: Keep the focus of each tree when the window gets or loses the system focus

- Files: `src/tree.rs`
- Why: The focused node can be in the tree of a page, which is grafted into the tree of the window. The old code wrote its local ID into the tree of the window as the focus. That tree has no such node, so the program stopped with "Focused ID is not in the node list". The change is the one of upstream commit `5626dc8bc628878413d2c0d0014e45509fa8d536` (#768, in release 0.39.0).
