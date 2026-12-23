#!/bin/bash
# Put the odea command on PATH as a link to an installed Odea.app.
# Never runs sudo, and never replaces anything but an earlier link.
set -euo pipefail

usage() {
    echo "Usage: bash packaging/macos/install-cli.sh [bin-directory]"
    echo "Links bin-directory/odea (default ~/.local/bin) to the app in"
    echo "\$APPLICATIONS_DIR (default /Applications)."
}

if [[ "${1:-}" == --help || "${1:-}" == -h ]]; then
    usage
    exit 0
fi
if [[ $# -gt 1 ]]; then
    usage >&2
    exit 1
fi

app="${APPLICATIONS_DIR:-/Applications}/Odea.app"
bindir="${1:-$HOME/.local/bin}"
# bundle.sh names the executable; the Homebrew cask links the same path.
executable="$app/Contents/MacOS/Odea"
if [[ ! -x "$executable" ]]; then
    echo "No Odea.app in ${APPLICATIONS_DIR:-/Applications}. Run make install first." >&2
    exit 1
fi

mkdir -p "$bindir"
link="$bindir/odea"
if [[ -e "$link" && ! -L "$link" ]]; then
    echo "Refusing to replace $link, which is not a link." >&2
    exit 1
fi
ln -sfn "$executable" "$link"
echo "Linked $link to $executable"
case ":$PATH:" in
    *":$bindir:"*) ;;
    *) echo "Add $bindir to PATH to run odea from a terminal." ;;
esac
