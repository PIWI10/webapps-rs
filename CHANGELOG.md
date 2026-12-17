# Changelog

## Unreleased (branch `vocal`)

- **Calls (experimental)**: `webapp-rs add … --media` lets a site use the microphone, camera and
  screen sharing, and turns WebRTC on for that app; `--webkit <dir>` makes one app restart on another
  WebKitGTK (built with libwebrtc by `scripts/build-webkit-webrtc.sh`). The `WebRTCEncodedTransform`
  feature is turned on so Discord's encrypted calls (DAVE) can go through. Real calls not tried yet.

## 0.2.0 (2026-12-09)

- **`webapp-rs`**: turn any website into a native app from the command line
  (`add`, `list`, `run`, `remove`), no Rust to write. Each app gets its config
  file, desktop launcher, icon, profile and `<id>-rs` shortcut.
- **`dolibarr-rs`**: the dark glass theme now works with any Dolibarr instance.
  The address comes from `dolibarr-rs set-url`; theme texts follow the language
  of the Dolibarr interface (English or French).
- Icons are fetched from each site (link tags, web manifest) and cached. No
  third-party logo ships with the project; a neutral icon is the fallback.
- Session import from Chromium, Google Chrome or Brave
  (`import-session [chromium|chrome|brave]`), opt-out with
  `WEBAPPS_NO_SESSION_IMPORT=1`. The keyring is only asked when needed.
- Sibling apps are found on the `PATH` and include the apps you added.
- The password-manager badge and Ctrl+Shift+L only exist when a helper is
  installed; the helper protocol is documented (`WEBAPPS_FILL_HELPER`).
- User style sheet and user script per app (`~/.config/webapps-rs/<id>.css`,
  `<id>.js`). The style sheet now adds to the built-in theme and is picked up
  live; style sheets also apply to plain-http sites (LAN services).
- Command line and menus in English or French, following the locale.
- `install.sh` (no root), release archives with prebuilt binaries.
- Fixed: a control command (`url`, `quit`, ...) racing with a launch could make
  the launch give up, or hang forever; `quit` could report an error although
  the app had stopped; `mailto:` links opened in a new window
  towards an address on the app's own domain were dropped.
- Unit tests, an end-to-end test with a real window, and CI on Ubuntu, Arch
  Linux, Fedora and Debian.

## 0.1.0 (2026-11-11)

- First version: the `webshell` base and the GitHub, Reddit, Audible, FT and
  Best GitHub Repos apps.
