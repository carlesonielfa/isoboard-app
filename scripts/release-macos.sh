#!/bin/sh
# Builds, signs, notarizes and verifies the macOS release app and DMG, and
# writes the signed update archive and its latest.json manifest.
#
# Requires a Developer ID Application identity in a keychain and notarization
# credentials in the environment, using either an App Store Connect API key
# (APPLE_API_KEY, APPLE_API_ISSUER, APPLE_API_KEY_PATH) or an Apple ID
# (APPLE_ID, APPLE_PASSWORD, APPLE_TEAM_ID). Tauri reads the same variables to
# notarize and staple the app; this script then signs, notarizes and staples
# the DMG that contains it.
#
# TAURI_SIGNING_PRIVATE_KEY (and TAURI_SIGNING_PRIVATE_KEY_PASSWORD when the
# key has one) signs the update archive for the public key in tauri.conf.json.
set -eu

cd "$(dirname "$0")/.."
. ./scripts/release-common.sh

check_release_inputs

[ -n "${APPLE_SIGNING_IDENTITY:-}" ] && [ "$APPLE_SIGNING_IDENTITY" != "-" ] ||
	fail 'set APPLE_SIGNING_IDENTITY to a Developer ID Application certificate'
security find-identity -v -p codesigning | grep -F "$APPLE_SIGNING_IDENTITY" | grep -q 'Developer ID Application' ||
	fail "no Developer ID Application identity matches APPLE_SIGNING_IDENTITY"

if [ -n "${APPLE_API_KEY:-}" ] && [ -n "${APPLE_API_ISSUER:-}" ] && [ -n "${APPLE_API_KEY_PATH:-}" ]; then
	[ -f "$APPLE_API_KEY_PATH" ] || fail "APPLE_API_KEY_PATH does not point to a file"
	set -- --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER"
elif [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_PASSWORD:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ]; then
	set -- --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID"
else
	fail 'set APPLE_API_KEY, APPLE_API_ISSUER and APPLE_API_KEY_PATH, or APPLE_ID, APPLE_PASSWORD and APPLE_TEAM_ID'
fi

bun run tauri build --bundles app,dmg --config '{"bundle":{"createUpdaterArtifacts":true}}'

bundle_dir=src-tauri/target/release/bundle
app="$bundle_dir/macos/isoboard.app"
dmg="$bundle_dir/dmg/isoboard_${version}_aarch64.dmg"
[ -d "$app" ] || fail "missing $app"
[ -f "$dmg" ] || fail "missing $dmg"
archive="$bundle_dir/macos/isoboard.app.tar.gz"
[ -f "$archive" ] && [ -f "$archive.sig" ] || fail "missing $archive or its signature"

codesign --force --sign "$APPLE_SIGNING_IDENTITY" --timestamp "$dmg"
xcrun notarytool submit "$dmg" "$@" --wait
xcrun stapler staple "$dmg"

codesign --verify --deep --strict --verbose=2 "$app"
# Screen Recording and Keychain grants follow the designated requirement, so
# it must name the bundle and the team rather than one build's code hash.
requirement=$(codesign --display --requirements - "$app" 2>&1)
printf '%s\n' "$requirement" | grep -q 'identifier "app.isoboard"' &&
	printf '%s\n' "$requirement" | grep -q 'certificate leaf\[subject.OU\]' ||
	fail "designated requirement is not stable across releases: $requirement"
xcrun stapler validate "$app"
spctl --assess --type execute --verbose=2 "$app"
xcrun stapler validate "$dmg"
spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"

# The archive is published as a release asset named after the version. The DMG
# keeps the same name in every release, so the website's download link can point
# at releases/latest/download/isoboard_aarch64.dmg without a lookup.
release_dir="$bundle_dir/release"
rm -rf "$release_dir"
mkdir -p "$release_dir"
asset="isoboard_${version}_aarch64.app.tar.gz"
cp "$dmg" "$release_dir/isoboard_aarch64.dmg"
cp "$archive" "$release_dir/$asset"
bun scripts/update-manifest.mjs write "$release_dir/latest.json" darwin-aarch64 "$asset" "$archive.sig"

printf 'release: notarized %s; assets in %s\n' "$dmg" "$release_dir"
