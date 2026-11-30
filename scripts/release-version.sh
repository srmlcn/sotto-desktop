#!/usr/bin/env bash
# Checks a release tag and prints its version for the release workflow.
#
# Tags are plain semver with a leading v, for example v0.1.0, and must match the
# version in Cargo.toml, which is the one place the version is set.
#
# Usage: scripts/release-version.sh v0.1.0
# Prints key=value lines (append them to $GITHUB_OUTPUT in CI).
set -euo pipefail

tag="${1:?usage: $0 vMAJOR.MINOR.PATCH}"
# Up to five digits per part keeps the range checks below from overflowing.
part='(0|[1-9][0-9]{0,4})'
if [[ ! "$tag" =~ ^v$part\.$part\.$part$ ]]; then
  echo "error: '$tag' is not vMAJOR.MINOR.PATCH (no leading zeros), e.g. v0.1.0" >&2
  exit 1
fi
major=${BASH_REMATCH[1]} minor=${BASH_REMATCH[2]} patch=${BASH_REMATCH[3]}
version="$major.$minor.$patch"

# A future Windows installer (.msi) only accepts versions up to 255.255.65535.
if (( major > 255 || minor > 255 || patch > 65535 )); then
  echo "error: $version is past 255.255.65535, the most a Windows installer accepts" >&2
  exit 1
fi

manifest="$(dirname "$0")/../Cargo.toml"
cargo_version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$manifest" | head -1)
if [[ "$cargo_version" != "$version" ]]; then
  echo "error: tag $tag doesn't match Cargo.toml version $cargo_version; bump Cargo.toml first" >&2
  exit 1
fi

echo "version=$version"
# Until 1.0.0, releases are marked as pre-releases.
if (( major == 0 )); then echo "prerelease=true"; else echo "prerelease=false"; fi
