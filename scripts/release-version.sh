#!/usr/bin/env bash
# Validates a release tag and prints the version in each format the build needs.
#
# Tags look like vMARKETING.BREAKING.FEATURE.FIX, for example v0.0.1.0:
#   MARKETING  the public version people talk about ("Sotto 1"); bumped by choice
#   BREAKING   incompatible change (protocol, storage or settings format)
#   FEATURE    new user-visible feature
#   FIX        bug fixes only
#
# Some platforms only accept three numbers, so the build also uses a "platform
# version", MARKETING.BREAKING.(FEATURE*100+FIX). It sorts in the same order as the
# tag as long as each part stays within the limits checked below, which come from the
# tightest format: a Windows installer's ProductVersion (255.255.65535).
#
# Usage: scripts/release-version.sh v0.0.1.0
# Prints key=value lines (append them to $GITHUB_OUTPUT in CI).
set -euo pipefail

tag="${1:?usage: $0 vMARKETING.BREAKING.FEATURE.FIX}"
# At most three digits per part, so the range checks below can't overflow.
part='(0|[1-9][0-9]{0,2})'
if [[ ! "$tag" =~ ^v$part\.$part\.$part\.$part$ ]]; then
  echo "error: '$tag' is not vMARKETING.BREAKING.FEATURE.FIX (four numbers of up to three digits, no leading zeros), e.g. v0.0.1.0" >&2
  exit 1
fi
marketing=${BASH_REMATCH[1]} breaking=${BASH_REMATCH[2]} feature=${BASH_REMATCH[3]} fix=${BASH_REMATCH[4]}

check() { # name value max
  if (( $2 > $3 )); then
    echo "error: $1 is $2, but the most the platform version can hold is $3" >&2
    exit 1
  fi
}
check MARKETING "$marketing" 255
check BREAKING "$breaking" 255
check FEATURE "$feature" 654
check FIX "$fix" 99

echo "version=$marketing.$breaking.$feature.$fix"
echo "platform_version=$marketing.$breaking.$((feature * 100 + fix))"
# Until the marketing number reaches 1, releases are marked as pre-releases.
if (( marketing == 0 )); then echo "prerelease=true"; else echo "prerelease=false"; fi
