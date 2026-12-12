# Checks shared by the release scripts. Source it from the repository root.

fail() {
	printf 'release: %s\n' "$1" >&2
	exit 1
}

# Sets version after checking that the three version fields match, that
# RELEASE_TAG names that version when it is set, that CHANGELOG.md has its
# section, and that the updater signing key is set.
check_release_inputs() {
	package_version=$(bun -e 'console.log(require("./package.json").version)')
	tauri_version=$(bun -e 'console.log(require("./src-tauri/tauri.conf.json").version)')
	cargo_version=$(sed -n 's/^version = "\(.*\)"$/\1/p' src-tauri/Cargo.toml | head -n 1)
	[ "$package_version" = "$tauri_version" ] && [ "$package_version" = "$cargo_version" ] ||
		fail "versions differ: package.json $package_version, tauri.conf.json $tauri_version, Cargo.toml $cargo_version"
	version=$package_version

	if [ -n "${RELEASE_TAG:-}" ] && [ "$RELEASE_TAG" != "v$version" ]; then
		fail "tag $RELEASE_TAG does not match app version $version"
	fi

	grep -Eq "^## $version( |\$)" CHANGELOG.md || fail "CHANGELOG.md has no section for $version"
	[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ] || fail 'set TAURI_SIGNING_PRIVATE_KEY to the updater signing key'
}
