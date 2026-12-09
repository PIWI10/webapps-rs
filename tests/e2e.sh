#!/usr/bin/env bash
# End-to-end test: real binaries, a real WebKitGTK window, a local web server.
#
#   tests/e2e.sh [BIN_DIR]        (default: target/release)
#
# Needs a display (Wayland or X11; a headless compositor or xvfb is fine),
# python3 and dbus-run-session. Everything it writes goes to a temporary HOME:
# your own apps, profiles and launchers are never touched, and the apps talk on
# a private D-Bus session.
set -euo pipefail

BIN_DIR="$(cd "${1:-target/release}" && pwd)"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [ -z "${E2E_INNER:-}" ]; then
  [ -n "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ] || { echo "e2e: no display (run under sway headless or xvfb-run)" >&2; exit 2; }
  export E2E_INNER=1
  exec dbus-run-session -- "$0" "$BIN_DIR"
fi

TMP="$(mktemp -d)"
export HOME="$TMP/home"
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share" XDG_CACHE_HOME="$HOME/.cache"
export LANG=C LC_ALL=C
export PATH="$TMP/bin:$PATH"
# no browser cookies to import, no GPU needed
export WEBAPPS_NO_SESSION_IMPORT=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
# a helper installed on this machine must not leak into the first half of the test
export WEBAPPS_FILL_HELPER=none
mkdir -p "$HOME" "$TMP/bin" "$XDG_CONFIG_HOME/webapps-rs"
cp "$BIN_DIR/webapp-rs" "$BIN_DIR/dolibarr-rs" "$TMP/bin/"

PORT=$((20000 + RANDOM % 20000))
BASE="http://127.0.0.1:$PORT"
python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$ROOT/tests/e2e/site" >"$TMP/http.log" 2>&1 &
HTTP_PID=$!

PASS=0
cleanup() {
  code=$?
  webapp-rs run e2e quit >/dev/null 2>&1 || true
  dolibarr-rs quit >/dev/null 2>&1 || true
  kill "$HTTP_PID" 2>/dev/null || true
  if [ "$code" -ne 0 ]; then
    echo "--- app log" >&2
    tail -n 40 "$TMP"/*.log >&2 2>/dev/null || true
  fi
  rm -rf "$TMP"
  exit "$code"
}
trap cleanup EXIT

ok() { PASS=$((PASS + 1)); echo "ok   $*"; }
die() { echo "FAIL $*" >&2; exit 1; }
# wait_for DESCRIPTION COMMAND… : retry for up to 30 s
wait_for() {
  local what="$1"; shift
  for _ in $(seq 1 150); do
    if "$@" >/dev/null 2>&1; then return 0; fi
    sleep 0.2
  done
  die "timeout: $what"
}
# wait_eq DESCRIPTION EXPECTED COMMAND… : retry until COMMAND prints EXPECTED
wait_eq() {
  local what="$1" want="$2" got=""; shift 2
  for _ in $(seq 1 150); do
    got="$("$@" 2>/dev/null || true)"
    if [ "$got" = "$want" ]; then return 0; fi
    sleep 0.2
  done
  die "timeout: $what (got: $got)"
}
js() { webapp-rs run e2e eval "$1"; }
BADGES='return [...document.querySelectorAll("button")].filter(b => b.textContent === "\u{1F511}").length'

wait_for "local web server" python3 -c "import urllib.request; urllib.request.urlopen('$BASE/')"

# ---------------------------------------------------------------- add / list
out="$(webapp-rs add "$BASE/" --name "E2E Test" --id e2e --search "$BASE/second.html?q={q}")"
echo "$out" | sed 's/^/     /'
CFG="$XDG_CONFIG_HOME/webapps-rs/apps/e2e.json"
ICON="$XDG_DATA_HOME/webapps-rs/icons/e2e.png"
LAUNCHER="$XDG_DATA_HOME/applications/webapp-rs-e2e.desktop"
grep -q '"name": "E2E Test"' "$CFG" || die "config not written"
ok "add writes the config"
[ -s "$ICON" ] || die "icon not written"
python3 - "$ICON" <<'PY' || die "icon is not the site icon"
import struct, sys
data = open(sys.argv[1], "rb").read()
assert data[:8] == b"\x89PNG\r\n\x1a\n"
w, h = struct.unpack(">II", data[16:24])
assert (w, h) == (96, 96), (w, h)
PY
ok "add fetches the icon the site advertises (96x96 PNG)"
grep -q "^Exec=$TMP/bin/webapp-rs run e2e %U$" "$LAUNCHER" || die "launcher Exec: $(grep ^Exec "$LAUNCHER")"
grep -q "^Icon=$ICON$" "$LAUNCHER" || die "launcher Icon"
grep -q "^StartupWMClass=e2e-rs$" "$LAUNCHER" || die "launcher WM class"
ok "add writes the desktop launcher"
webapp-rs list | grep -q "^e2e  *E2E Test  *$BASE/" || die "list: $(webapp-rs list)"
ok "list shows the app"
if webapp-rs add "$BASE/" --id e2e >/dev/null 2>&1; then die "add overwrote an existing app"; fi
if webapp-rs add https://github.com >/dev/null 2>&1; then die "add accepted a bundled app id"; fi
ok "add refuses an existing id and a bundled app id"
[ -L "$TMP/bin/e2e-rs" ] || die "shortcut link not created"
[ "$(e2e-rs --version)" = "E2E Test (webapps-rs $(webapp-rs --version | cut -d' ' -f2))" ] || die "e2e-rs --version: $(e2e-rs --version)"
ok "the <id>-rs link runs the app"

# ---------------------------------------------------------------- run
echo 'window.__userJs = 42;' > "$XDG_CONFIG_HOME/webapps-rs/e2e.js"
if webapp-rs run e2e url >/dev/null 2>&1; then die "url answered with no instance running"; fi
WEBAPP_DEBUG=1 webapp-rs run e2e --hidden >"$TMP/app.log" 2>&1 &
APP_PID=$!
wait_for "app answers on D-Bus" webapp-rs run e2e url
wait_eq "page loaded" '"webapps-rs e2e"' js 'return document.title'
ok "run opens the site (title read back through eval)"
[ "$(webapp-rs run e2e url)" = "$BASE/" ] || die "url: $(webapp-rs run e2e url)"
ok "url returns the page address"
[ "$(js 'return window.__userJs')" = "42" ] || die "user JS not injected"
ok "user script ~/.config/webapps-rs/<id>.js is injected"
echo 'body { background-color: rgb(1, 2, 3) !important; }' > "$XDG_CONFIG_HOME/webapps-rs/e2e.css"
wait_eq "user CSS" '"rgb(1, 2, 3)"' js 'return getComputedStyle(document.body).backgroundColor'
ok "user style sheet ~/.config/webapps-rs/<id>.css is applied, even created while the app runs"
echo 'body { background-color: rgb(4, 5, 6) !important; }' > "$XDG_CONFIG_HOME/webapps-rs/e2e.css"
wait_eq "CSS hot reload" '"rgb(4, 5, 6)"' js 'return getComputedStyle(document.body).backgroundColor'
ok "the style sheet is reloaded when the file changes"
[ "$(js "$BADGES")" = "0" ] || die "fill badge shown without a helper"
ok "no password badge without a helper installed"

webapp-rs run e2e open /second.html
wait_eq "open /second.html" "$BASE/second.html" webapp-rs run e2e url
ok "open /path navigates on the site"
webapp-rs run e2e search "rust webkit"
wait_eq "search" "$BASE/second.html?q=rust+webkit" webapp-rs run e2e url
ok "search fills the site's search URL"

webapp-rs run e2e >/dev/null # second launch = show the running instance
[ "$(pgrep -c -f "webapp-rs run e2e --hidden")" = "1" ] || die "second launch started a second instance"
ok "single instance: a second launch only raises the window"
if [ -n "${SWAYSOCK:-}" ] && command -v swaymsg >/dev/null; then
  wait_for "window app_id" sh -c 'swaymsg -t get_tree | grep -q "\"app_id\": \"e2e-rs\""'
  ok "the window's app_id is e2e-rs (matches StartupWMClass)"
fi

webapp-rs run e2e quit
wait_for "quit" sh -c "! kill -0 $APP_PID"
ok "quit stops the app"

# ---------------------------------------------------------------- fill helper
cat > "$TMP/bin/fake-helper" <<'SH'
#!/bin/sh
printf '{"username":"alice","password":"secret"}'
SH
chmod +x "$TMP/bin/fake-helper"
WEBAPPS_FILL_HELPER=fake-helper WEBAPP_DEBUG=1 webapp-rs run e2e --hidden >"$TMP/app2.log" 2>&1 &
APP_PID=$!
wait_for "app with helper" webapp-rs run e2e url
wait_eq "fill badge" "1" js "$BADGES"
ok "the password badge appears once a helper is installed"
webapp-rs run e2e quit
wait_for "quit" sh -c "! kill -0 $APP_PID"

# ---------------------------------------------------------------- remove
webapp-rs remove e2e --purge >/dev/null
[ ! -e "$CFG" ] && [ ! -e "$ICON" ] && [ ! -e "$LAUNCHER" ] && [ ! -e "$TMP/bin/e2e-rs" ] && [ ! -e "$XDG_DATA_HOME/webapps-rs/e2e" ] \
  || die "remove --purge left files behind"
ok "remove --purge deletes config, icon, launcher, link and profile"

# ---------------------------------------------------------------- dolibarr-rs
set +e
dolibarr-rs >"$TMP/dolibarr.log" 2>&1
code=$?
set -e
[ "$code" = "2" ] && grep -q "set-url" "$TMP/dolibarr.log" || die "unconfigured dolibarr-rs: exit $code"
ok "dolibarr-rs without an address explains how to set one (exit 2)"
dolibarr-rs set-url "$BASE/dolibarr" --name "My ERP" >/dev/null
DCFG="$XDG_CONFIG_HOME/webapps-rs/apps/dolibarr.json"
grep -q "\"url\": \"$BASE/dolibarr/\"" "$DCFG" && grep -q '"theme": "dolibarr"' "$DCFG" || die "dolibarr config: $(cat "$DCFG")"
ok "dolibarr-rs set-url writes the config"
WEBAPP_DEBUG=1 dolibarr-rs --hidden >"$TMP/dolibarr-app.log" 2>&1 &
APP_PID=$!
wait_for "dolibarr-rs answers" dolibarr-rs url
wait_eq "glass theme script" "true" dolibarr-rs eval 'return window.__wsGlass === true'
ok "dolibarr-rs loads the configured address with the glass theme"
echo 'body { outline-color: rgb(7, 8, 9) !important; }' > "$XDG_CONFIG_HOME/webapps-rs/dolibarr.css"
wait_eq "user CSS over the theme" '["rgb(7, 8, 9)",true]' dolibarr-rs eval \
  'return [getComputedStyle(document.body).outlineColor, getComputedStyle(document.documentElement).getPropertyValue("--n-font") !== ""]'
ok "a user style sheet adds to the built-in theme instead of replacing it"
dolibarr-rs quit
wait_for "quit" sh -c "! kill -0 $APP_PID"

echo
echo "e2e: $PASS checks passed"
