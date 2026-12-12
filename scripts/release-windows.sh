#!/bin/sh
# Builds the Windows release installer and writes its update entry in
# latest.json. Runs in Git Bash.
#
# TAURI_SIGNING_PRIVATE_KEY (and TAURI_SIGNING_PRIVATE_KEY_PASSWORD when the
# key has one) signs the installer for the public key in tauri.conf.json, which
# is how installed apps verify the update. The installer is not Authenticode
# signed.
set -eu

cd "$(dirname "$0")/.."
. ./scripts/release-common.sh

check_release_inputs

bun run tauri build --bundles nsis --config '{"bundle":{"createUpdaterArtifacts":true}}'

bundle_dir=src-tauri/target/release/bundle
installer="$bundle_dir/nsis/isoboard_${version}_x64-setup.exe"
[ -f "$installer" ] && [ -f "$installer.sig" ] || fail "missing $installer or its signature"
# Local inference needs the llama.cpp libraries, the C++ runtime they import
# and both backend folders beside the program.
script=src-tauri/target/release/nsis/x64/installer.nsi
for file in llama.dll mtmd.dll msvcp140.dll 'backends\cpu\ggml-cpu-x64.dll' 'backends\vulkan\ggml-vulkan.dll'; do
	grep -qF "\"/oname=$file\"" "$script" || fail "the installer does not include $file"
done

# The installer keeps the same asset name in every release, so the website's
# download link can point at releases/latest/download/isoboard_x64-setup.exe.
# Installed apps download the same file to update.
release_dir="$bundle_dir/release"
rm -rf "$release_dir"
mkdir -p "$release_dir"
asset=isoboard_x64-setup.exe
cp "$installer" "$release_dir/$asset"
bun scripts/update-manifest.mjs write "$release_dir/latest.json" windows-x86_64 "$asset" "$installer.sig"

printf 'release: built %s; assets in %s\n' "$installer" "$release_dir"
