# Shell swapping

A key feature of Armature: the entire browser shell (not just themes) is swappable.
Shells are web components, so swapping is a matter of loading a different shell bundle.

## Shells

- **Focus first**: minimal, distraction-free default shell.
- **Familiar Face**: classic browser-shaped shell for new users.
- Additional shells (tiling, vertical tabs, experimental) are encouraged.

## Settings

Settings should be exposed as a stable key/value service rather than being owned by any
shell. Shells consume the settings API. The settings UI itself may ship with the
browser (versioned, stable) or be overridden by a shell; either way storage/migration
lives in the service layer so shells don't break across versions.

## Safe mode / fallback

A broken shell must not brick the browser. Entry points (TBD): command-line flag,
keyboard shortcut held at launch, or automatic fallback after a crash loop. A built-in
default shell is always available and cannot be uninstalled.

## Registry

Shells are registered via a manifest (name, entry HTML, default prefs). The chosen
shell is persisted per profile.
