#!/bin/sh
set -eu

REPOSITORY="${NEKOSTREAM_REPOSITORY:-nekoo-moe/NekoStream-CLI}"
VERSION="${NEKOSTREAM_VERSION:-latest}"

fail() {
  printf 'NekoStream install failed: %s\n' "$1" >&2
  exit 1
}

[ "$(uname -s)" = Linux ] || fail 'This installer currently supports Linux x64. Use install.ps1 on Windows.'
case "$(uname -m)" in
  x86_64|amd64) ARCH=x64 ;;
  *) fail "No Linux release is published for CPU architecture $(uname -m)." ;;
esac

TARGET="linux-${ARCH}"
ASSET="nekostream-${TARGET}.tar.gz"
BASE="${NEKOSTREAM_RELEASE_BASE_URL:-https://github.com/${REPOSITORY}/releases}"
API_BASE="${NEKOSTREAM_API_BASE_URL:-https://api.github.com}"

command -v tar >/dev/null 2>&1 || fail 'tar is required. Install tar, then rerun this command.'
USE_GH=0
if [ "$BASE" = "https://github.com/${REPOSITORY}/releases" ] && [ "$API_BASE" = 'https://api.github.com' ] && command -v gh >/dev/null 2>&1 && gh auth status --hostname github.com >/dev/null 2>&1; then
  USE_GH=1
else
  command -v curl >/dev/null 2>&1 || fail 'curl is required for public downloads. Install curl, or authenticate GitHub CLI with gh auth login.'
fi

if [ "$VERSION" = latest ]; then
  if [ "$USE_GH" -eq 1 ]; then
    VERSION=$(GH_HOST=github.com gh release view --repo "$REPOSITORY" --json tagName --jq .tagName) || fail 'Could not query the latest release with GitHub CLI. Check repository access with gh auth status.'
  else
    latest_json=$(curl -fLsS --retry 2 -H 'Accept: application/vnd.github+json' -H 'User-Agent: NekoStream-CLI-Installer' "${API_BASE}/repos/${REPOSITORY}/releases/latest") || fail 'Could not query the latest GitHub release. Check your network connection or GitHub CLI authentication.'
    VERSION=$(printf '%s\n' "$latest_json" | sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
  fi
  [ -n "$VERSION" ] || fail 'Could not determine the latest release version.'
else
  case "$VERSION" in
    v*) ;;
    *) VERSION="v${VERSION}" ;;
  esac
fi
case "$VERSION" in
  *[!A-Za-z0-9._-]*|'') fail 'NEKOSTREAM_VERSION must be a release tag such as v2026.11.1.' ;;
esac

DOWNLOAD_BASE="${BASE}/download/${VERSION}"
TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/nekostream-install.XXXXXX") || fail 'Could not create a temporary directory.'
cleanup() { rm -rf "$TMP_DIR"; }
trap cleanup EXIT HUP INT TERM

if [ "$USE_GH" -eq 1 ]; then
  GH_HOST=github.com gh release download "$VERSION" --repo "$REPOSITORY" --pattern "$ASSET" --pattern "$ASSET.sha256" --dir "$TMP_DIR" || fail "Could not download $ASSET and its checksum from release $VERSION with GitHub CLI."
else
  curl -fLsS --retry 2 "$DOWNLOAD_BASE/$ASSET" -o "$TMP_DIR/$ASSET" || fail "Could not download $ASSET from release $VERSION. Check your network connection or GitHub CLI authentication."
  curl -fLsS --retry 2 "$DOWNLOAD_BASE/$ASSET.sha256" -o "$TMP_DIR/$ASSET.sha256" || fail "Could not download the SHA-256 file for $ASSET."
fi
EXPECTED=$(awk 'NR == 1 { print $1; exit }' "$TMP_DIR/$ASSET.sha256")
if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL=$(sha256sum "$TMP_DIR/$ASSET" | awk '{ print $1 }')
elif command -v shasum >/dev/null 2>&1; then
  ACTUAL=$(shasum -a 256 "$TMP_DIR/$ASSET" | awk '{ print $1 }')
else
  fail 'sha256sum or shasum is required to verify the download.'
fi
[ -n "$EXPECTED" ] && [ "$EXPECTED" = "$ACTUAL" ] || fail 'SHA-256 verification failed; the downloaded archive may be incomplete or altered.'

tar -xzf "$TMP_DIR/$ASSET" -C "$TMP_DIR" || fail 'Could not unpack the release archive.'
PACKAGE_DIR="$TMP_DIR/nekostream-${TARGET}"
[ -x "$PACKAGE_DIR/nekostream" ] || fail 'The release archive does not contain the expected Rust executable.'
[ -x "$PACKAGE_DIR/player/nekostream-player" ] || fail 'The release archive is missing the Rust player.'
[ -f "$PACKAGE_DIR/player/player-bundle.json" ] || fail 'The release archive is missing the player manifest.'
for cef_asset in libcef.so icudtl.dat resources.pak chrome_100_percent.pak chrome_200_percent.pak locales/en-US.pak; do
  [ -f "$PACKAGE_DIR/player/cef/$cef_asset" ] || fail "The release archive is missing CEF $cef_asset."
done

DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
INSTALL_DIR="${NEKOSTREAM_INSTALL_DIR:-$DATA_HOME/nekostream}"
BIN_DIR="${NEKOSTREAM_BIN_DIR:-$HOME/.local/bin}"
mkdir -p "$INSTALL_DIR/releases" "$BIN_DIR" || fail 'Could not create the installation directories.'
INSTALL_DIR=$(CDPATH= cd -- "$INSTALL_DIR" && pwd -P) || fail 'Could not resolve the installation directory.'
BIN_DIR=$(CDPATH= cd -- "$BIN_DIR" && pwd -P) || fail 'Could not resolve the command directory.'
RELEASES_DIR="$INSTALL_DIR/releases"
RELEASE_DIR="$RELEASES_DIR/$VERSION"
STAGING_DIR="$RELEASES_DIR/.${VERSION}.staging.$$"
BACKUP_DIR="$RELEASES_DIR/.${VERSION}.backup.$$"
LAUNCHER="$BIN_DIR/nekostream"

if [ -e "$LAUNCHER" ] && ! grep -q 'Managed by the NekoStream installer' "$LAUNCHER"; then
  fail "A different command already exists at $LAUNCHER. Choose another NEKOSTREAM_BIN_DIR or remove that command first."
fi
rm -rf "$STAGING_DIR" "$BACKUP_DIR"
mv "$PACKAGE_DIR" "$STAGING_DIR" || fail 'Could not stage the release files.'
if [ -e "$RELEASE_DIR" ]; then
  mv "$RELEASE_DIR" "$BACKUP_DIR" || fail 'Could not replace the previous files for this version.'
fi
if ! mv "$STAGING_DIR" "$RELEASE_DIR"; then
  [ ! -e "$BACKUP_DIR" ] || mv "$BACKUP_DIR" "$RELEASE_DIR"
  fail 'Could not install the release files.'
fi
rm -rf "$BACKUP_DIR"

# Point a stable symlink at the selected version so upgrades need no PATH edits.
CURRENT_LINK="$INSTALL_DIR/current"
NEW_LINK="$INSTALL_DIR/.current.$$"
rm -f "$NEW_LINK"
ln -s "releases/$VERSION" "$NEW_LINK" || fail 'Could not create the active-version link.'
mv -Tf "$NEW_LINK" "$CURRENT_LINK" || fail 'Could not select the active version.'

shell_quote() {
  printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}
LAUNCHER_TMP="$BIN_DIR/.nekostream.$$"
{
  printf '#!/bin/sh\n# Managed by the NekoStream installer.\n'
  printf 'app_root=%s\n' "$(shell_quote "$INSTALL_DIR")"
  printf 'bin_root=%s\n' "$(shell_quote "$BIN_DIR")"
  printf 'export NEKOSTREAM_INSTALL_DIR="$app_root"\n'
  printf 'export NEKOSTREAM_BIN_DIR="$bin_root"\n'
  printf 'export NEKOSTREAM_PLAYER_DIR="${NEKOSTREAM_PLAYER_DIR:-$app_root/current/player}"\n'
  printf 'exec "$app_root/current/nekostream" "$@"\n'
} > "$LAUNCHER_TMP"
chmod 755 "$LAUNCHER_TMP"
mv -f "$LAUNCHER_TMP" "$LAUNCHER" || fail 'Could not install the global command launcher.'

# Start the verified, selected bundle once so its maintenance also migrates
# leftovers from releases that predate automatic cleanup. A busy file or a
# diagnostic failure must not turn a successful installation into a failure.
NEKOSTREAM_INSTALL_DIR="$INSTALL_DIR" NEKOSTREAM_BIN_DIR="$BIN_DIR" \
  "$RELEASE_DIR/nekostream" --player-dir "$RELEASE_DIR/player" doctor --json \
  </dev/null >/dev/null 2>&1 || :

printf 'Installed NekoStream %s for %s.\n' "$VERSION" "$TARGET"
printf 'Command: %s\n' "$LAUNCHER"
case ":${PATH}:" in
  *":${BIN_DIR}:"*) printf 'Try: nekostream --help\n' ;;
  *) printf 'Add this directory to PATH, then reopen your terminal: %s\n' "$BIN_DIR" ;;
esac
printf 'The Rust CLI and player are installed together. Try: %s doctor --json\n' "$LAUNCHER"
