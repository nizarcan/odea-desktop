#!/usr/bin/env bash
# Usage: bash packaging/test-install.sh ubuntu:24.04 dist/packages/0.8.0 [legacy-packages]
# Run on the matching architecture, with a C compiler and Docker available.
set -euo pipefail

image=${1:?Supply a Debian, Ubuntu or Fedora container image}
packages=$(realpath "${2:?Supply a native-packages output directory}")
legacy_packages=$(realpath "${3:-$packages/legacy}")
case "$(uname -m)" in
  x86_64) target=linux-amd64 ;;
  aarch64) target=linux-arm64 ;;
  *) echo 'Unsupported test architecture' >&2; exit 1 ;;
esac
case "$image" in
  ubuntu:*|debian:*) format=deb ;;
  fedora:*) format=rpm ;;
  *) echo 'Unsupported test distribution' >&2; exit 1 ;;
esac
package_dir="$packages/packages/$target/$format"
test -d "$package_dir"
legacy_mount=()
if [[ -d "$legacy_packages" ]]; then
  legacy_mount=(--volume "$legacy_packages:/legacy:ro")
fi
script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
checks=$(mktemp -d)
trap 'rm -rf -- "$checks"' EXIT
cc -std=c99 -Wall -Wextra -Werror "$script_dir/check-runtime-libs.c" -ldl -o "$checks/check-runtime-libs"

docker run --rm \
  --volume "$package_dir:/packages:ro" \
  --volume "$checks:/checks:ro" \
  "${legacy_mount[@]}" \
  --env "FORMAT=$format" \
  "$image" sh -ec '
    set -- /packages/*."$FORMAT"
    test "$#" -eq 1
    test -f "$1"
    mkdir -p /root/.config/fastpotify /root/.config/otherplayer
    printf "%s\n" "preserve-existing-settings" > /root/.config/fastpotify/rename-fixture
    printf "%s\n" "preserve-existing-settings" > /root/.config/otherplayer/rename-fixture
    if [ "$FORMAT" = deb ]; then
      apt-get update
      if [ -d /legacy ]; then
        DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends /legacy/*.deb
        dpkg-query -W fastpotify
      fi
      DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$1"
      dpkg-query -W odea
      if [ -d /legacy ]; then dpkg-query -W fastpotify; fi
    else
      if [ -d /legacy ]; then
        dnf install -y --setopt=install_weak_deps=False /legacy/*.rpm
        rpm -q fastpotify
      fi
      dnf install -y --setopt=install_weak_deps=False "$1"
      rpm -q odea
      if [ -d /legacy ]; then rpm -q fastpotify; fi
    fi
    # --version exercises linked libraries; the probe checks dlopen libraries
    # without installing a desktop, compiler, interpreter or test dependencies.
    # Trace the isolated fixture assertions so a failed check identifies itself.
    set -x
    if [ -d /legacy ]; then fastpotify --version; else test ! -e /usr/bin/fastpotify; fi
    test ! -e /usr/bin/otherplayer
    odea --version
    test -f /usr/bin/odea
    test ! -L /usr/bin/odea
    if [ -d /legacy ]; then test ! -L /usr/bin/fastpotify; fi
    test -f /usr/share/licenses/odea/LICENSE
    test ! -e /usr/share/licenses/otherplayer
    if [ "$FORMAT" = deb ]; then
      # Slim Debian/Ubuntu images exclude /usr/share/doc at installation time.
      # Verify the regular file in the package, not the intentionally stripped root.
      dpkg-deb --contents "$1" | grep -E "^-.* ./usr/share/doc/odea/README.md$"
    else
      test -f /usr/share/doc/odea/README.md
    fi
    test ! -e /usr/share/doc/otherplayer
    /checks/check-runtime-libs
    test -s "/usr/share/applications/odea.desktop"
    test -s "/usr/share/icons/hicolor/scalable/apps/odea.svg"
    grep -qx "Exec=odea" "/usr/share/applications/odea.desktop"
    grep -qx "Icon=odea" "/usr/share/applications/odea.desktop"
    grep -qx "StartupWMClass=odea" "/usr/share/applications/odea.desktop"
    test ! -e /usr/share/applications/otherplayer.desktop
    test ! -e /usr/share/icons/hicolor/scalable/apps/otherplayer.svg
    if [ -d /legacy ]; then
      test -s /usr/share/applications/fastpotify.desktop
      test -s /usr/share/icons/hicolor/scalable/apps/fastpotify.svg
    else
      test ! -e /usr/share/applications/fastpotify.desktop
      test ! -e /usr/share/icons/hicolor/scalable/apps/fastpotify.svg
    fi
    test -s /usr/share/odea/omarchy/odea.json.tpl
    test -x /usr/share/odea/omarchy/odea-theme
    test ! -e /usr/share/otherplayer
    test "$(cat /root/.config/fastpotify/rename-fixture)" = preserve-existing-settings
    test "$(cat /root/.config/otherplayer/rename-fixture)" = preserve-existing-settings
    if [ "$FORMAT" = deb ]; then
      apt-get remove -y odea
    else
      dnf remove -y odea
    fi
    if [ -d /legacy ]; then fastpotify --version; else test ! -e /usr/bin/fastpotify; fi
    test ! -e /usr/bin/odea
    test ! -e /usr/bin/otherplayer
    if [ -d /legacy ]; then test -s /usr/share/applications/fastpotify.desktop; fi
    if [ -d /legacy ]; then test -s /usr/share/icons/hicolor/scalable/apps/fastpotify.svg; fi
    test ! -e /usr/share/applications/odea.desktop
    test ! -e /usr/share/icons/hicolor/scalable/apps/odea.svg
    test ! -e /usr/share/odea/omarchy/odea.json.tpl
    test ! -e /usr/share/odea/omarchy/odea-theme
    test ! -e /usr/share/applications/otherplayer.desktop
    test ! -e /usr/share/icons/hicolor/scalable/apps/otherplayer.svg
    test "$(cat /root/.config/fastpotify/rename-fixture)" = preserve-existing-settings
    test "$(cat /root/.config/otherplayer/rename-fixture)" = preserve-existing-settings
  '
