<!-- vitrine:debut -->
<p align="center">
  <img src="docs/vitrine/logo.png" width="200" alt="webapps-rs logo">
</p>

<h1 align="center">webapps-rs: any site as a native Linux app, in Rust</h1>

<p align="center"><b>Your everyday sites in real native windows, without one Chromium per app.</b></p>

<p align="center">
  One command turns any site into an app with its own profile, launcher and icon, a single instance, and control from the command line or D-Bus.<br>
  Rust on tao + wry/WebKitGTK. Ships GitHub, Reddit, Audible, FT and a glass theme for Dolibarr.
</p>

<p align="center">
  <img src="docs/vitrine/badge-1.png" height="24" alt="Rust: tao + wry">
  <img src="docs/vitrine/badge-2.png" height="24" alt="Linux: WebKitGTK">
  <img src="docs/vitrine/badge-3.png" height="24" alt="CI: Ubuntu · Arch · Fedora · Debian">
  <img src="docs/vitrine/badge-4.png" height="24" alt="license: MIT">
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#bundled-apps">Bundled apps</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#any-site-as-an-app">Any site as an app</a> ·
  <a href="#dolibarr-themed">Dolibarr, themed</a> ·
  <a href="#what-every-app-gets">What every app gets</a>
</p>

<p align="center">
  <a href="#quick-start"><img src="docs/vitrine/bouton-1.png" height="36" alt="Quick start"></a>
  <a href="#any-site-as-an-app"><img src="docs/vitrine/bouton-2.png" height="36" alt="Any site as an app"></a>
</p>

<p align="center">
  <img src="docs/vitrine/hero.png" width="100%" alt="Excalidraw added with one command, and Dolibarr with the bundled glass theme (public demo data).">
</p>
<p align="center"><sub>Excalidraw added with one command, and Dolibarr with the bundled glass theme (public demo data).</sub></p>
<!-- vitrine:fin -->

**English** · [Français](README.fr.md)

webapps-rs turns websites into native Linux apps: one light WebKitGTK window per site, written
in Rust, instead of one `chromium --app=URL` process tree per site. Each app has its own window,
its own profile, a single instance you can drive from the command line, and the session you
already have in your browser.

It ships with ready-made apps (GitHub, Reddit, Audible, FT, Best GitHub Repos, a themed
Dolibarr) and with `webapp-rs`, which makes an app out of any address in one command.

## Quick start

```sh
git clone https://github.com/PIWI10/webapps-rs && cd webapps-rs
./install.sh                              # builds, installs to ~/.local, no root
webapp-rs add https://excalidraw.com      # any site becomes an app
```

```
config     ~/.config/webapps-rs/apps/excalidraw.json
icon       ~/.local/share/webapps-rs/icons/excalidraw.png
launcher   ~/.local/share/applications/webapp-rs-excalidraw.desktop

App « Excalidraw » ready  →  excalidraw-rs
```

The app is now in your launcher, with the site's own icon. From a terminal: `excalidraw-rs`,
`excalidraw-rs toggle`, `excalidraw-rs quit`.

![Excalidraw added with webapp-rs add](docs/screenshots/webapp-excalidraw.png)

## Bundled apps

| App | Command | Site | Extras |
|---|---|---|---|
| GitHub | `github-rs` | github.com | repository search |
| Reddit | `reddit-rs` | reddit.com | search |
| Audible | `audible-rs` | audible.fr, audible.com | dark glass theme, tray icon (playback goes on with the window closed) |
| FT | `ft-rs` | ft.com | search |
| Best GitHub Repos | `bestgh-rs` | bestgithubrepositories.com | search |
| Dolibarr | `dolibarr-rs` | your own Dolibarr | dark glass theme, command bar (Ctrl+K) |
| anything else | `webapp-rs` | any address | see below |

## Screenshots

| Dolibarr, glass theme (public demo data) | A list in the same theme |
|---|---|
| ![Dolibarr dashboard](docs/screenshots/dolibarr.png) | ![Dolibarr third parties](docs/screenshots/dolibarr-list.png) |

| Audible, glass theme | Best GitHub Repos |
|---|---|
| ![Audible](docs/screenshots/audible.png) | ![Best GitHub Repos](docs/screenshots/bestgh.png) |

## Any site as an app

`webapp-rs` needs no Rust and no rebuild: an app is a small JSON file.

```sh
webapp-rs add https://excalidraw.com                 # name, id and icon come from the site
webapp-rs add http://192.168.1.20:8123 --name "Home" # a service on your LAN
webapp-rs add https://music.example.com --tray       # keeps playing with the window closed
webapp-rs list
webapp-rs run home                                   # or simply: home-rs
webapp-rs remove home --purge                        # --purge also deletes its profile
```

| Option of `add` | Effect |
|---|---|
| `--name NAME`, `--id ID` | display name and identifier (default: taken from the domain) |
| `--host DOMAIN` | another domain kept inside the window (repeatable), for instance a login provider |
| `--search URL` | the site's search address, with `{q}` where the query goes |
| `--theme NAME` | a built-in theme (`webapp-rs themes`; today: `dolibarr`) |
| `--tray` | tray icon; closing the window hides it |
| `--size WxH`, `--user-agent UA`, `--icon FILE` | window size, user agent, your own icon |
| `--no-launcher`, `--force` | skip the desktop launcher; replace an app with the same id |

The config lives in `~/.config/webapps-rs/apps/<id>.json` and can be edited by hand:

```json
{
  "name": "Home",
  "url": "http://192.168.1.20:8123/",
  "hosts": ["192.168.1.20"],
  "tray": true,
  "width": 1200.0,
  "height": 850.0
}
```

## Dolibarr, themed

`dolibarr-rs` shows any Dolibarr instance (tested on 23 and 24, eldy theme) in a neutral dark
glass theme: module rail, context panel, cards, a command bar with global search (Ctrl+K),
collapsible list filters, record actions under the banner, a PDF preview that fills its
window. Nothing is removed from Dolibarr, and printing keeps the original theme. The texts the
theme adds follow the language of your Dolibarr interface (English or French).

```sh
dolibarr-rs set-url https://erp.example.com   # once
dolibarr-rs                                   # then use the launcher
```

Several instances? Add the others with `webapp-rs add https://other.example.com --theme dolibarr`.

Known limit: WebKit does not keep Dolibarr's session cookie between launches, so you sign in
again each time you start the app.

## What every app gets

- **Its own window and profile**: `~/.local/share/webapps-rs/<id>/`. Window size and zoom are
  remembered in `~/.config/webapps-rs/<id>.json`.
- **Your browser session, imported once**: on first launch the cookies of the app's domains
  are read from Chromium, Google Chrome or Brave and copied into the app, so you are already
  signed in. `<app> import-session [chromium|chrome|brave]` does it again on demand.
- **A single instance you can drive**: a second launch raises the window; every app answers on
  the command line and on D-Bus (below).
- **Links that go to the right place**: a click to another site opens your browser, or the
  sibling app when that site has one (a GitHub link clicked in Reddit opens `github-rs`).
  Redirects, embedded frames and sign-in pages stay inside the app.
- **Native notifications**: web notifications become desktop notifications; clicking one raises
  the window.
- **Browser comforts**: downloads go to your download folder, zoom with Ctrl + / - / 0,
  back and forward with Alt+← / Alt+→ or the mouse side buttons, reload with Ctrl+R or F5.
- **The site's own icon**, fetched once from the site (link tags, web manifest) and cached.
  This project ships no third-party logo; offline, a neutral icon is used until the next launch.
- **English or French** command line and menus, following your locale.

## Command line and D-Bus

```
github-rs [--hidden] [URL]              start, or raise the running instance
github-rs show | hide | toggle | quit | reload
github-rs open URL|/path                navigate
github-rs search TEXT                   the site's search
github-rs url                           address of the current page
github-rs import-session [chromium|chrome|brave]
github-rs icon [--refresh | FILE]       path of the icon; refresh it or set your own
```

The same commands work for every app (`webapp-rs run ID …` or `ID-rs …` for the ones you
added). `toggle` is handy on a keyboard shortcut. Each instance owns the D-Bus name
`fr.piwi.webapps.<Name>` with the interface `fr.piwi.WebApp` at `/fr/piwi/WebApp`.

## Customising a site

- `~/.config/webapps-rs/<id>.css`: your style sheet for the site, applied on top of the app's
  built-in theme if it has one. It is picked up as soon as you save it, no restart needed.
- `~/.config/webapps-rs/<id>.js`: your script, run at the start of every page of the site.
  It is read when the app starts.

## Calls: microphone, camera, screen sharing (experimental)

`--media` lets a site use the microphone, the camera and screen sharing, and turns WebRTC on for that
app only (`"media": true` in its JSON file). Calls also need a WebKitGTK built **with WebRTC**:

- WebKitGTK 2.54 and older (what distributions ship today) either have no WebRTC at all, or use the
  GStreamer backend, which has no *frame transforms*. Discord encrypts every call (DAVE) through frame
  transforms (`RTCRtpScriptTransform`), so its voice cannot work there.
- WebKit switched to **libwebrtc** in July 2026. [`scripts/build-webkit-webrtc.sh`](scripts/build-webkit-webrtc.sh)
  builds that WebKitGTK from git and installs it apart from the system one (about 25 minutes on 10 cores).
  `--webkit <folder>/lib` makes one app restart on it; every other app keeps the system WebKit.
- webapps-rs then turns on the `WebRTCEncodedTransform` feature, which WebKit ships off by default.

```bash
scripts/build-webkit-webrtc.sh            # → ~/.local/opt/webkitgtk-webrtc
webapp-rs add https://discord.com/app --name Discord --media \
  --webkit ~/.local/opt/webkitgtk-webrtc/lib \
  --user-agent "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.4 Safari/605.1.15" \
  --host discordapp.com --host discordapp.net --host discord.gg
```

The Safari user agent matters: with a Chrome one, Discord would take its Chrome-only path
(`createEncodedStreams`), which WebKit does not have. To add Vencord, drop its web build
(`browser.js`, `browser.css`) as `~/.config/webapps-rs/discord.js` and `discord.css`.

State (2026-12-17): in that app, on discord.com, a local WebRTC loopback passes audio frames through
`RTCRtpScriptTransform` both ways, like Chromium does; with the system WebKitGTK 2.54.5 no frame goes
through. A real Discord call has not been tried yet.

## Password manager (optional)

When a helper program is installed, password fields get a small key badge and Ctrl+Shift+L
fills the sign-in form of the page you are on. The shortcut is caught by the app, not by the
page, so a site cannot trigger it.

The helper is any program that answers `HELPER fill-url URL` with
`{"username": "…", "password": "…"}` on its standard output (or fails with a message on
standard error). Point `WEBAPPS_FILL_HELPER` at it, or name it `op-glass` and put it on your
`PATH`. Without a helper nothing is shown; `WEBAPPS_FILL_HELPER=none` turns the feature off.
Filling only happens on `https` pages of the app's own domains.

## Installation

**From a release** (prebuilt x86_64 binaries): download the archive from the
[releases page](https://github.com/PIWI10/webapps-rs/releases), then

```sh
tar xzf webapps-rs-*-x86_64-linux.tar.gz && cd webapps-rs-*-x86_64-linux
./install.sh
```

You only need the runtime libraries: WebKitGTK 4.1 (`webkit2gtk-4.1` on Arch,
`libwebkit2gtk-4.1-0` on Debian and Ubuntu, `webkit2gtk4.1` on Fedora).

**From source**: install the build dependencies, then run `./install.sh` in a checkout.

| Distribution | Build dependencies |
|---|---|
| Arch Linux | `sudo pacman -S --needed webkit2gtk-4.1 gtk3 libsoup3 base-devel rust` |
| Debian, Ubuntu | `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev build-essential pkg-config` and Rust 1.88 or newer ([rustup](https://rustup.rs)) |
| Fedora | `sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel gcc pkgconf-pkg-config cargo` |

`./install.sh` puts the binaries in `~/.local/bin` and a launcher per app in
`~/.local/share/applications`. It never needs root and never replaces a launcher you already
have for an app.

```sh
./install.sh webapp github     # only some apps
./install.sh --no-launchers    # binaries only
./install.sh --uninstall       # remove binaries and launchers; settings and profiles are kept
PREFIX=~/apps ./install.sh       # binaries in ~/apps/bin
```

## Compatibility

- **Linux, x86_64**, Wayland or X11 (GTK 3). Used daily on Hyprland (Omarchy); the end-to-end
  test runs under sway and under Xvfb.
- **Distributions**: the build and the unit tests run in CI on Ubuntu, Arch Linux, Fedora and
  Debian stable, with exactly the dependency commands above.
- **Nothing requires Omarchy.** The integrations are optional and detected at run time: the
  tray icon needs a StatusNotifierItem host (Waybar, KDE, GNOME with the AppIndicator
  extension), notifications need a notification daemon, session import needs `secret-tool`.
- **Session import** reads the default profile of Chromium, Google Chrome or Brave and
  decrypts cookies with the key those browsers keep in the Secret Service keyring (GNOME
  Keyring, KeePassXC…). Chromium is the one used daily here; Chrome and Brave share the same
  format but have not been tried on a real profile yet. KWallet and Firefox are not supported.
  `WEBAPPS_NO_SESSION_IMPORT=1` disables the automatic import.
- **NVIDIA on Wayland**: `__NV_DISABLE_EXPLICIT_SYNC=1` is set at startup, otherwise
  WebKitGTK's DMA-BUF renderer dies with "Error 71 (Protocol error)".

## How it works

```
webshell/            the base crate
  src/lib.rs         window, profile, single instance (D-Bus), CLI, links, notifications, zoom
  src/config.rs      apps described by a JSON file (webapp-rs, dolibarr-rs)
  src/chromium.rs    cookie import: SQLite, AES-128-CBC, PBKDF2 key from the keyring
  src/icon.rs        site icon discovery (link tags, web manifest), conversion to PNG
  src/registry.rs    sibling apps: which installed app handles which domain
  src/desktop.rs     desktop launchers
  src/opfill.rs      password-manager helper, answer through a private FIFO
  src/tray.rs        StatusNotifierItem tray icon
  src/themes/        built-in themes (dolibarr)
apps/<id>/           one thin crate per bundled app (an AppSpec and optional CSS/JS)
apps/webapp/         webapp-rs: add, list, run, remove
tests/e2e.sh         end-to-end test: real binaries, real window, local web server
```

The stack is [tao](https://github.com/tauri-apps/tao) and
[wry](https://github.com/tauri-apps/wry) on WebKitGTK, zbus for D-Bus, ksni for the tray.
A bundled app is twenty lines: an `AppSpec` (domains, search address, optional CSS and JS)
handed to `webshell::run`. To add one, copy `apps/github/`.

Session cookies are read with SQLite in immutable mode, so the browser can keep running. The
keyring secret is only requested when a cookie of the app's domains actually needs it, and it
never leaves memory. Details are at the top of `webshell/src/chromium.rs`.

## Development

```sh
cargo test --workspace                         # unit tests
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release && tests/e2e.sh          # end-to-end, needs a display (or xvfb-run -a)
```

The end-to-end test starts a local web server and real app windows in a temporary home
directory, on a private D-Bus session: it never touches your own apps.

- `WEBAPP_DEBUG=1 <app>` enables the WebKit inspector and `<app> eval 'return document.title'`.
- `WEBAPP_DEV=1 <app>` starts a development instance next to your normal one (separate D-Bus
  name, copy of the profile). In that mode `<id>.css` replaces the built-in theme instead of
  adding to it, to work on a full copy of a theme with live reload.

## Privacy and limits

- No telemetry, no server of ours: the apps talk to the sites you open and to nothing else.
  The only extra request is the one that fetches a site's icon, once.
- Session import copies cookies between two programs of yours, on your machine. It is
  automatic on first launch; see Compatibility to turn it off.
- These apps are web views, not clients of an API. Whatever a site does in a browser, it does
  here; a site that blocks WebKit will not work.
- This project is not affiliated with the sites it opens. Names and logos belong to their
  owners; icons are downloaded from each site at run time and are not redistributed.

## License

[MIT](LICENSE).

<!-- vitrine:famille:debut -->
---

<p align="center"><sub>
  <b>Rust apps</b>, from the same family:<br>
  <a href="https://github.com/PIWI10/FM-RS">FM-RS</a> ·
  <a href="https://github.com/PIWI10/zapfast-glass">ZapFast Glass</a>
</sub></p>
<!-- vitrine:famille:fin -->
