#!/bin/sh
# Installs the pinned bddkit into ~/.local/bin and the pinned plugins for this
# user, and downloads the pinned axe-core next to this script for the browser suite.
set -eu
version=0.8.2
axe_version=4.14.1
axe_sha256=29348999450cdf2849a8e70b7912fc2da85a849da39c0d0d5394f51d4a9ed95c

installer=$(curl -fsSL "https://raw.githubusercontent.com/bddkit/bddkit/v$version/install.sh")
printf '%s\n' "$installer" | BDDKIT_INSTALL_DIR="$HOME/.local/bin" sh -s -- --version "$version"

for plugin in api@0.3.0 db@0.1.1 vault@0.2.1 exec@0.5.0 script@0.2.1 browser@0.4.5; do
    "$HOME/.local/bin/bddkit" plugin install "$plugin"
done

# The accessibility checker that the browser suite puts into each page. It gets
# its name only when it is whole and right.
axe="$(dirname "$0")/axe.min.js"
curl -fsSL -o "$axe.part" "https://cdn.jsdelivr.net/npm/axe-core@$axe_version/axe.min.js"
# macOS has no sha256sum.
if command -v sha256sum >/dev/null; then sum=sha256sum; else sum="shasum -a 256"; fi
if ! echo "$axe_sha256  $axe.part" | $sum -c - >/dev/null; then
    rm -f "$axe.part"
    echo "axe-core $axe_version: wrong checksum" >&2
    exit 1
fi
mv "$axe.part" "$axe"
