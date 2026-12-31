#!/usr/bin/env bash
# Parse the whole installer before executing it when piped into bash.
(
    set -euo pipefail

    fail() {
        printf 'Veyra: %s\n' "$*" >&2
        exit 1
    }

    usage='Usage: install.sh [--uninstall | --purge | --help]'
    (( $# <= 1 )) || fail "$usage"
    case "${1-}" in
        -h|--help)
            echo "$usage"
            echo "No arguments: install or update Veyra for the current user."
            echo "--uninstall: remove Veyra but keep its settings."
            echo "--purge: uninstall and delete Veyra settings and AppImage overrides."
            exit 0 ;;
        --uninstall|--purge) ;;
        *) (( $# == 0 )) || fail "$usage" ;;
    esac

    releases=https://github.com/v3ndettaaa/veyra/releases
    app_id=dev.veyra.ControlCenter
    bin="${HOME:?}/.local/bin"
    data="${XDG_DATA_HOME:-$HOME/.local/share}"
    [[ $data == /* ]] || data="$HOME/.local/share"
    launcher="$data/applications/$app_id.desktop"
    icon="$data/icons/hicolor/scalable/apps/$app_id.svg"

    # Match Veyra's protection for links and Git-managed dotfiles.
    veyra_managed_path() {
        local path=$1 links
        [[ $path == /* ]] || return 0
        if [[ -f $path ]]; then
            links=$(stat -c %h -- "$path") || return 0
            (( links > 1 )) && return 0
        fi
        while [[ -n $path && $path != / ]]; do
            if [[ -L $path || -f $path/.git || -f $path/.git/HEAD ]]; then
                return 0
            fi
            path=${path%/*}
        done
        return 1
    }

    veyra_remove_local_file() {
        if veyra_managed_path "$1"; then
            printf 'Kept externally managed path %s\n' "$1"
        else
            rm -f -- "$1"
        fi
    }

    if (( $# )); then
        for path in "$bin/veyra" "$launcher" "$icon"; do
            veyra_remove_local_file "$path"
        done
        if [[ $1 == --purge ]]; then
            config="${XDG_CONFIG_HOME:-$HOME/.config}"
            [[ $config == /* ]] || config="$HOME/.config"
            # Integrated launchers still reference icons in the data directory.
            veyra_remove_local_file "$config/veyra/config.toml"
            veyra_remove_local_file "$data/veyra/appimages.json"
        fi
        echo "Finished removing local Veyra files."
        exit 0
    fi

    [[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] ||
        fail "Prebuilt releases currently support Linux x86_64 only."
    for tool in curl sha256sum tar gzip install mkdir mktemp mv sed stat; do
        command -v "$tool" >/dev/null || fail "Missing required command: $tool"
    done
    for path in "$bin/veyra" "$launcher" "$icon"; do
        if veyra_managed_path "$path"; then
            fail "Externally managed path $path. Update it through your dotfiles."
        fi
    done

    download() {
        curl --proto '=https' -fsSL --retry 3 --connect-timeout 15 -o "$2" "$1"
    }

    # Stage beside the executable so an update can replace a running copy atomically.
    mkdir -p "$bin"
    tmp=$(mktemp -d "$bin/.veyra.XXXXXXXX")
    trap 'rm -rf -- "$tmp"' EXIT
    cd "$tmp"

    echo "Checking the latest Veyra release..."
    download "$releases/latest/download/SHA256SUMS.txt" SHA256SUMS.txt
    # Pin the download to the version named in the published checksum file.
    tag=
    while read -r hash file; do
        if [[ $file =~ ^veyra-(v[0-9]+\.[0-9]+\.[0-9]+)-x86_64-linux\.tar\.gz$ ]]; then
            tag=${BASH_REMATCH[1]}
            break
        fi
    done < SHA256SUMS.txt
    [[ -n $tag && $hash =~ ^[[:xdigit:]]{64}$ ]] || fail "No matching Linux archive in SHA256SUMS.txt."

    echo "Downloading Veyra $tag..."
    download "$releases/download/$tag/$file" "$file"
    printf '%s  %s\n' "$hash" "$file" | sha256sum --check - ||
        fail "Checksum verification failed. Installation stopped."
    tar -xzf "$file" ./veyra ./veyra.svg "./$app_id.desktop"

    # Desktop sessions may not have ~/.local/bin on PATH. Escape the quoted Exec argument.
    executable=$(printf '%s' "$bin/veyra" | sed 's/\\/\\\\\\\\/g; s/["$`]/\\\\&/g; s/%/%%/g')
    while IFS= read -r line || [[ -n $line ]]; do
        if [[ $line == Exec=veyra ]]; then
            printf 'Exec="%s"\n' "$executable"
        elif [[ $line == 'Categories=System;Settings;Utility;' ]]; then
            echo 'Categories=System;'
        else
            printf '%s\n' "$line"
        fi
    done < "$app_id.desktop" > launcher.desktop

    install -m755 veyra veyra.new
    install -Dm644 veyra.svg "$icon"
    install -Dm644 launcher.desktop "$launcher"
    mv -fT veyra.new "$bin/veyra"
    printf 'Installed Veyra %s at %s/veyra\n' "$tag" "$bin"
    echo "Open Veyra from your application menu. If already running, restart it."
)
