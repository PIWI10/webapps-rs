#!/bin/sh
# webapps-rs installer. No root needed: everything goes under ~/.local.
#
#   ./install.sh                    install every app and the webapp-rs tool
#   ./install.sh webapp github ft   install only these
#   ./install.sh --no-launchers     binaries only, no desktop launchers
#   ./install.sh --uninstall        remove what this script installed
#
# From a release archive the prebuilt binaries in ./bin are used. From a source
# checkout the workspace is built first (cargo build --release).
#
# PREFIX (default ~/.local) chooses where the binaries go: $PREFIX/bin.
set -eu

ALL="webapp github reddit ft audible bestgh chess dolibarr"
HERE=$(cd "$(dirname "$0")" && pwd)
PREFIX=${PREFIX:-$HOME/.local}
BIN_DIR=$PREFIX/bin
APPS_DIR=${XDG_DATA_HOME:-$HOME/.local/share}/applications

say() { printf '%s\n' "$*"; }
die() { printf 'install.sh: %s\n' "$*" >&2; exit 1; }

app_name() {
  case "$1" in
    github) echo "GitHub" ;;
    reddit) echo "Reddit" ;;
    ft) echo "FT" ;;
    audible) echo "Audible" ;;
    bestgh) echo "Best GitHub Repos" ;;
    chess) echo "Chess.com" ;;
    dolibarr) echo "Dolibarr" ;;
  esac
}

app_categories() {
  case "$1" in
    github | bestgh) echo "Development;" ;;
    audible) echo "AudioVideo;Audio;" ;;
    dolibarr) echo "Office;Finance;" ;;
    chess) echo "Game;BoardGame;" ;;
    *) echo "Network;" ;;
  esac
}

build_hint() {
  id=""
  [ -r /etc/os-release ] && id=$(. /etc/os-release && echo "${ID:-} ${ID_LIKE:-}")
  say "Build dependencies (WebKitGTK 4.1, GTK 3, libsoup 3, a C compiler, Rust 1.88 or newer):"
  case " $id " in
    *" arch "*)
      say "  sudo pacman -S --needed webkit2gtk-4.1 gtk3 libsoup3 base-devel rust" ;;
    *" debian "* | *" ubuntu "*)
      say "  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev build-essential pkg-config curl"
      say "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh    # if your distribution's Rust is older than 1.88" ;;
    *" fedora "* | *" rhel "*)
      say "  sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel gcc pkgconf-pkg-config cargo" ;;
    *)
      say "  Arch:           sudo pacman -S --needed webkit2gtk-4.1 gtk3 libsoup3 base-devel rust"
      say "  Debian/Ubuntu:  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev build-essential pkg-config"
      say "  Fedora:         sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel gcc pkgconf-pkg-config cargo" ;;
  esac
}

# ---------------------------------------------------------------- arguments
uninstall=0
launchers=1
apps=""
for arg in "$@"; do
  case "$arg" in
    --uninstall) uninstall=1 ;;
    --no-launchers) launchers=0 ;;
    -h | --help) sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) die "unknown option: $arg" ;;
    *)
      case " $ALL " in
        *" $arg "*) apps="$apps $arg" ;;
        *) die "unknown app: $arg (available: $ALL)" ;;
      esac ;;
  esac
done
[ -n "$apps" ] || apps=$ALL

# ---------------------------------------------------------------- uninstall
if [ "$uninstall" = 1 ]; then
  for id in $apps; do
    rm -f "$BIN_DIR/$id-rs" "$APPS_DIR/webapps-rs-$id.desktop"
    say "removed  $id-rs"
  done
  say
  say "Kept: your settings (~/.config/webapps-rs) and profiles (~/.local/share/webapps-rs)."
  say "Apps added with 'webapp-rs add' are removed with 'webapp-rs remove ID'."
  exit 0
fi

# ---------------------------------------------------------------- binaries
if [ -x "$HERE/bin/webapp-rs" ]; then
  SRC=$HERE/bin
else
  command -v cargo >/dev/null 2>&1 || { build_hint; die "cargo not found"; }
  if command -v pkg-config >/dev/null 2>&1 && ! pkg-config --exists webkit2gtk-4.1 gtk+-3.0 libsoup-3.0; then
    build_hint
    die "missing development libraries"
  fi
  say "Building (cargo build --release)..."
  (cd "$HERE" && cargo build --release --locked) || { build_hint; die "build failed"; }
  SRC=$HERE/target/release
fi

mkdir -p "$BIN_DIR"
for id in $apps; do
  [ -x "$SRC/$id-rs" ] || die "$SRC/$id-rs not found"
  # replace atomically: an app that is running keeps its old binary until restarted
  cp "$SRC/$id-rs" "$BIN_DIR/.$id-rs.new"
  chmod 755 "$BIN_DIR/.$id-rs.new"
  mv -f "$BIN_DIR/.$id-rs.new" "$BIN_DIR/$id-rs"
  say "installed  $BIN_DIR/$id-rs"
done

# ---------------------------------------------------------------- launchers
if [ "$launchers" = 1 ]; then
  mkdir -p "$APPS_DIR"
  for id in $apps; do
    [ "$id" = webapp ] && continue # a command-line tool; its apps get their launcher from 'webapp-rs add'
    file=$APPS_DIR/webapps-rs-$id.desktop
    # leave alone a launcher you already have for this app
    other=$(grep -l -E "^Exec=(.*/)?$id-rs( |\$)" "$APPS_DIR"/*.desktop 2>/dev/null | grep -v -F "$file" | head -n 1 || true)
    if [ -n "$other" ]; then
      say "launcher   kept $other"
      continue
    fi
    if [ "$id" = dolibarr ] && [ ! -f "${XDG_CONFIG_HOME:-$HOME/.config}/webapps-rs/apps/dolibarr.json" ]; then
      say "launcher   dolibarr: set your address first (dolibarr-rs set-url https://...), then run ./install.sh dolibarr"
      continue
    fi
    # the icon is the one the site publishes, fetched once (a neutral icon when offline)
    icon=$("$BIN_DIR/$id-rs" icon 2>/dev/null || true)
    name=$(app_name "$id")
    {
      echo "[Desktop Entry]"
      echo "Version=1.0"
      echo "Type=Application"
      echo "Name=$name"
      echo "Comment=$name (webapps-rs)"
      echo "Exec=$BIN_DIR/$id-rs %U"
      echo "Icon=${icon:-applications-internet}"
      echo "Terminal=false"
      echo "StartupNotify=false"
      echo "StartupWMClass=$id-rs"
      echo "Categories=$(app_categories "$id")"
    } >"$file"
    say "launcher   $file"
  done
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) say; say "Note: $BIN_DIR is not in your PATH. Add it to use the commands from a terminal." ;;
esac
say
say "Done. Turn any site into an app:  webapp-rs add https://example.com"
