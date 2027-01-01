#!/bin/bash
# The Intel runner has no Bash bottle. Build only the shell, without Homebrew's shared libraries.
set -euo pipefail
export HOMEBREW_NO_AUTO_UPDATE=1
cache="$RUNNER_TEMP/camframe-bash"
version=$1
expected=$version
# Homebrew omits the patch number on a new minor release.
if [[ $version != *.*.* ]]; then expected=$version.0; fi

check_bash() {
  [[ -f "$cache/bash" && -x "$cache/bash" && -f "$cache/sha256" ]] || return 1
  [[ $(shasum -a 256 < "$cache/bash") == "$(cat "$cache/sha256")" ]] || return 1
  [[ $("$cache/bash" --noprofile --norc -c 'echo "${BASH_VERSINFO[0]}.${BASH_VERSINFO[1]}.${BASH_VERSINFO[2]}"') == "$expected" ]]
}

if ! check_bash; then
  src=$(mktemp -d)
  # Homebrew verifies the source and patch checksums before applying the patches.
  brew unpack --patch --destdir="$src" bash
  cd "$src/bash-$version"
  ./configure --disable-nls --disable-readline --without-bash-malloc
  make -j 3 bash
  mkdir -p "$cache"
  install -m 755 bash "$cache/bash"
  shasum -a 256 < "$cache/bash" > "$cache/sha256"
  check_bash
fi
echo "Verified Bash $version"
echo "$cache" >> "$GITHUB_PATH"
