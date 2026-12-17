#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
binary=$(realpath "$1")
archive=$(realpath -m "$2")
ceiling=2.35

header=$(readelf -h "$binary")
grep -Eq 'Class:[[:space:]]+ELF64' <<<"$header"
grep -Eq 'Machine:[[:space:]]+Advanced Micro Devices X86-64' <<<"$header"
dynamic=$(readelf -d "$binary")
version_info=$(readelf --version-info "$binary")
if grep -Eq 'GLIBC_PRIVATE|GLIBC_ABI_DT_RELR' <<<"$version_info" ||
    grep -Eq '\(RELR\)|\[libsteam_api\.so\]' <<<"$dynamic"; then
    echo "Not a portable default-controller build: private/new glibc ABI or Steam SDK dependency" >&2
    exit 1
fi
highest=$(grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' <<<"$version_info" |
    sed 's/^GLIBC_//' | sort -Vu | tail -1)
test -n "$highest"
if [[ "$(printf '%s\n' "$highest" "$ceiling" | sort -V | tail -1)" != "$ceiling" ]]; then
    echo "Binary requires glibc $highest, above the Deck build ceiling $ceiling" >&2
    exit 1
fi
links=$(ldd "$binary")
printf '%s\n' "$links"
if grep -q 'not found' <<<"$links"; then
    echo "A required runtime library is missing inside the compatibility build environment" >&2
    exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
bundle="$tmp/food-fight-deck"
mkdir "$bundle"
install -m 0755 "$binary" "$bundle/food_fight"
cp -R "$root/assets" "$bundle/assets"
cp "$root/LICENSE" "$root/ATTRIBUTIONS.md" "$bundle/"
cat >"$bundle/run-food-fight.sh" <<'LAUNCH'
#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
cd -- "$here"
export BEVY_ASSET_ROOT="$here"
export STEAM_GAME_ID="${STEAM_GAME_ID:-${SteamGameId:-0}}"
exec "$here/food_fight" "$@"
LAUNCH
chmod 0755 "$bundle/run-food-fight.sh"
cat >"$bundle/PLAYTEST.txt" <<'DOC'
CAFETERIA FOOD FIGHT — STEAM DECK PR PLAYTEST

Download the Actions artifact, unzip GitHub's outer download, then extract the
.tar.gz to a folder under your Deck home directory. Keep assets beside the
executable. In Desktop Mode open Konsole in food-fight-deck and run:
  ./run-food-fight.sh

For Gaming Mode, add run-food-fight.sh as a Non-Steam Game in Desktop Steam,
keep the extracted directory intact, then switch to Gaming Mode and launch it.
No Distrobox or Rust toolchain is needed to run the downloaded build. If a file
manager discarded permissions, run:
  chmod +x run-food-fight.sh food_fight

This is the default gilrs controller build. Use a Gamepad controller layout for
the Steam shortcut; no Steam SDK feature, app ID 480 file, or Steam developer
account is needed. Start enters the lobby, A/South joins, then Start readies up.
Use left stick to move, right stick to aim, A/South to pick up food or a launcher,
X/West for a melee item, RT to throw or fire, and RB for melee/defense.
When caught, hold A/South to recover faster.
DOC
{
    printf 'Source: %s\nArchitecture: Linux ELF64 x86-64\nHighest required glibc: %s\nAllowed glibc ceiling: %s\n' "${GITHUB_SHA:-local build}" "$highest" "$ceiling"
    printf 'Locked dependencies: '
    sha256sum "$root/Cargo.lock" | cut -d' ' -f1
    printf 'Linked system libraries:\n'
    sed -n 's/.*Shared library: \[\(.*\)\]/  \1/p' <<<"$dynamic"
} >"$bundle/BUILD.txt"

mkdir -p "$(dirname -- "$archive")"
tar -czf "$archive" -C "$tmp" food-fight-deck
echo "Created $archive (Linux x86-64, glibc $highest)"
