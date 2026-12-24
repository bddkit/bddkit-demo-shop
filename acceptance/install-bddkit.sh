#!/bin/sh
# Installs the pinned bddkit into ~/.local/bin and the pinned plugins for this user.
set -eu
version=0.8.2

installer=$(curl -fsSL "https://raw.githubusercontent.com/bddkit/bddkit/v$version/install.sh")
printf '%s\n' "$installer" | BDDKIT_INSTALL_DIR="$HOME/.local/bin" sh -s -- --version "$version"

for plugin in api@0.3.0 db@0.1.1 vault@0.2.1 exec@0.5.0 script@0.2.1; do
    "$HOME/.local/bin/bddkit" plugin install "$plugin"
done
