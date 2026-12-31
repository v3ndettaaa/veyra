#!/usr/bin/env bash
set -euo pipefail

tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/test home" XDG_CONFIG_HOME="$tmp/config" XDG_DATA_HOME="$tmp/data"
id=dev.veyra.ControlCenter
binary="$HOME/.local/bin/veyra"
launcher="$XDG_DATA_HOME/applications/$id.desktop"
icon="$XDG_DATA_HOME/icons/hicolor/scalable/apps/$id.svg"
config="$XDG_CONFIG_HOME/veyra/config.toml"
overrides="$XDG_DATA_HOME/veyra/appimages.json"
app="$HOME/Applications/Keep.AppImage"
app_icon="$XDG_DATA_HOME/veyra/icons/keep.svg"

for path in "$binary" "$launcher" "$icon" "$config" "$overrides" "$app" "$app_icon"; do
    install -Dm644 /dev/null "$path"
done

if bash -s -- --uninstall unexpected < install.sh; then
    exit 1
fi
[[ -f $binary && -f $config ]]
bash -s -- --uninstall < install.sh
[[ ! -e $binary && ! -e $launcher && ! -e $icon ]]
[[ -f $config && -f $overrides && -f $app && -f $app_icon ]]

touch "$binary" "$launcher" "$icon"
bash -s -- --purge < install.sh
[[ ! -e $binary && ! -e $launcher && ! -e $icon ]]
[[ ! -e $config && ! -e $overrides && -f $app && -f $app_icon ]]
bash install.sh --purge

# Keep managed files even when the user purges Veyra's local settings.
mkdir -p "$tmp/dotfiles" "$XDG_DATA_HOME/veyra/.git"
rmdir "$XDG_CONFIG_HOME/veyra"
ln -s "$tmp/dotfiles" "$XDG_CONFIG_HOME/veyra"
printf 'managed' > "$tmp/dotfiles/config.toml"
touch "$XDG_DATA_HOME/veyra/.git/HEAD" "$overrides"
ln -s "$tmp/dotfiles/launcher.desktop" "$launcher"
ln "$app" "$icon"
touch "$binary"
bash install.sh --purge
[[ ! -e $binary && -L $launcher && -f $icon && -f $overrides ]]
[[ $(cat "$config") == managed ]]
