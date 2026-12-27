#!/usr/bin/env bash
# Builds Cuzdone from source and installs it for the current user (Linux and macOS).
# Uninstall on Linux: app/install.sh --uninstall   Your data is never removed.
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
if [ "$(uname)" = Darwin ]; then
  cargo build --release
  ./macos-app.sh "$CARGO_TARGET_DIR/release/cuzdone" "$CARGO_TARGET_DIR"
  mkdir -p "$HOME/Applications"; rm -rf "$HOME/Applications/Cuzdone.app"
  mv "$CARGO_TARGET_DIR/Cuzdone.app" "$HOME/Applications/"
  echo "Installed: $HOME/Applications/Cuzdone.app"
  exit
fi
DATA=${XDG_DATA_HOME:-$HOME/.local/share}; BIN=$HOME/.local/bin
ICONS=$DATA/icons/hicolor/scalable/apps; ICON=$ICONS/cuzdone-wallet.svg; MENU=$DATA/applications/cuzdone.desktop
if [ "${1:-}" = --uninstall ]; then
  rm -f "$BIN/cuzdone" "$ICON" "$ICONS/cuzdone.svg" "$MENU"; echo "Removed. Your data is still in $DATA/cuzdone"; exit
fi
cargo build --release
install -Dm755 "$CARGO_TARGET_DIR/release/cuzdone" "$BIN/cuzdone"
install -Dm644 cuzdone.svg "$ICON"
rm -f "$ICONS/cuzdone.svg"   # The old icon: menus cache icons by name, so a new icon gets a new name
mkdir -p "$(dirname "$MENU")"; sed "s|^Exec=.*|Exec=\"$BIN/cuzdone\"|" cuzdone.desktop > "$MENU"
echo "Installed: $BIN/cuzdone. Open Cuzdone from your application menu."
