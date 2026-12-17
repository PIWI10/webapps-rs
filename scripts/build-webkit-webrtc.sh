#!/usr/bin/env bash
# Compile WebKitGTK (API 4.1, GTK 3) avec WebRTC sur libwebrtc, et l'installe à part, sans
# toucher au WebKit du système. Les apps lancées avec `--webkit <dossier>/lib` l'utilisent ;
# les autres gardent celui du système.
#
#   scripts/build-webkit-webrtc.sh [DOSSIER]     défaut : ~/.local/opt/webkitgtk-webrtc
#
# Pourquoi : jusqu'à WebKitGTK 2.54, WebRTC passe par GStreamer (webrtcbin), sans transformations
# de trames ; les appels chiffrés de Discord (DAVE) en ont besoin. WebKit utilise libwebrtc depuis
# juillet 2026, mais les archives publiées ne contiennent pas libwebrtc : il faut le dépôt git.
#
# Arch : pacman -S --needed cmake ninja clang lld gperf unifdef nasm ruby ruby-stdlib glib2-devel \
#        libevent alsa-lib opus libpulse
# Durée constatée : ~25 min sur 10 cœurs (Ryzen/Core récents), ~2 Go de sources, ~200 Mo installés.
set -euo pipefail

prefix="${1:-$HOME/.local/opt/webkitgtk-webrtc}"
src="${WEBKIT_SRC:-$HOME/.local/src/webkitgtk-webrtc}"
jobs="${JOBS:-$(( $(nproc) > 4 ? $(nproc) / 2 : 2 ))}"

if [ ! -d "$src/.git" ]; then
  git clone --depth 1 --filter=blob:none --sparse https://github.com/WebKit/WebKit "$src"
  git -C "$src" sparse-checkout set Source Tools/MiniBrowser Tools/Scripts Tools/glib Tools/gtk Tools/TestWebKitAPI
fi

export CC=clang CXX=clang++ LDFLAGS="-fuse-ld=lld"
export CFLAGS="-O2 -pipe -fcf-protection=none" CXXFLAGS="-O2 -pipe -fcf-protection=none"
cmake -S "$src" -B "$src/build" -G Ninja \
  -DPORT=GTK -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_INSTALL_LIBEXECDIR=lib \
  -DCMAKE_INSTALL_RPATH="$prefix/lib" \
  -DUSE_GTK4=OFF -DUSE_SOUP2=OFF -DENABLE_WEB_RTC=ON \
  -DENABLE_DOCUMENTATION=OFF -DENABLE_INTROSPECTION=OFF -DENABLE_MINIBROWSER=ON \
  -DENABLE_SPEECH_SYNTHESIS=OFF -DUSE_LIBBACKTRACE=OFF -DENABLE_API_TESTS=OFF -DUSE_FLITE=OFF
nice -n 19 ninja -C "$src/build" -j "$jobs"
ninja -C "$src/build" install

echo "✓ WebKitGTK avec WebRTC : $prefix/lib"
echo "  Exemple : webapp-rs add https://discord.com/app --name Discord --media --webkit $prefix/lib"
