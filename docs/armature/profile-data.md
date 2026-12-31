# Profile data

Armature keeps saved logins, credit cards, addresses, bookmarks and history in the stores Firefox uses: Mozilla's
application-services crates, vendored in `third_party/application-services` (see the `.md` beside it). The crate
`components/profile_data` wraps them, and servoshell exposes it to the web chrome through the `profile.*` requests in
`docs/armature/shell-api.md`. The plan, including Firefox Sync, is `.claude/plans/profile-data-and-firefox-sync.md` in
the main tree.

- **Files:** `logins.db`, `autofill.db` and `places.db` in the profile's config directory. Nothing is kept with
  `--temporary-storage` or without a config directory.
- **Encryption:** logins and card numbers are encrypted with one key (Mozilla's `db-crypto` JWK). The key is one item
  in the desktop keyring (Secret Service attributes `application=org.armature.Browser`, `kind=profile-key`,
  `profile=<UUID of the profile directory>`). Without a keyring the store stays off rather than writing unencrypted.
  The store opens on first use, so a run that never touches saved data never asks for the keyring.
- **Reveal gate:** showing a password or card number runs `pkcheck` for `org.armature.Browser.reveal-secret`, defined
  in `resources/org.armature.Browser.policy` (`auth_self_keep`). The policy must be installed in
  `/usr/share/polkit-1/actions/`; the installer is to do this. Until it is installed, reveal is refused with a message
  that says how to install it.
- **Threads:** the stores live on the `ProfileData` thread; replies reach the chrome through a channel the window's
  event loop drains. The keyring is read on that thread, and the reveal check runs on a thread of its own.
- **NSS:** application-services encrypts with NSS. On Linux the build links the system `libnss3` through `pkg-config`
  (vendored change AA-002), so the system's `nss` package is a runtime dependency.

## Site data

Cookies and HTTP logins are in `cookie_jar.json` and `auth_cache.json`. They are written about 10 seconds after a change, at
exit, and when the user clears the site data. A new file replaces the old one only when it is complete, so a crash during
the write loses at most the last changes. `cookies.md` says which
requests get a cookie. Web storage is in `webstorage/`, and databases and cache storage are in `clientstorage/`.
`SiteDataManager::clear_all_public_data` deletes all of it, also while pages are open.

Privacy windows use other threads for the network and for storage. Only the files of their databases reach the disk, in
`private/`. The constellation forgets everything when the last document of a privacy window ended
(`forget_private_session_when_over`). Exit removes `private/`, and so does the next start after a crash.

## Crash logs

`ports/servoshell/crash_log.rs` writes a text file to `crashes/` in the config directory when Rust panics or, on
Windows, when the program faults. Only the newest 20 files stay, and nothing is sent anywhere. Web addresses in the
error are replaced with `[address]`. An error that the engine survives, such as one of a single page, is written too.

Each file names the build, the thread, the error, its place in the source and the calls that led to it, as places in
the program. `mach package` keeps the program and its symbols in `target/symbols/<build>/`. To read a log:

    powershell -File support/windows/read-crash.ps1 crash-1.txt target\symbols\<build>\servoshell.exe
