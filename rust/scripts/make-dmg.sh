#!/usr/bin/env bash
# Makes and verifies the Mac disk image. macOS sometimes still holds the folder ("Resource busy") on
# a GitHub runner, so that one failure is tried again, at most three times in all.
# Usage: make-dmg.sh <volume name> <folder> <dmg file>
set -uo pipefail

log=$(mktemp)
trap 'rm -f "$log"' EXIT

for try in 1 2 3; do
  hdiutil create -volname "$1" -srcfolder "$2" -ov -format UDZO "$3" 2>&1 | tee "$log"
  status=${PIPESTATUS[0]}
  if [ "$status" -eq 0 ]; then hdiutil verify "$3"; exit; fi
  if ! grep -q 'Resource busy' "$log"; then break; fi
  echo "::warning title=Disk image was busy::Try $try of 3 could not make the disk image."
  if [ "$try" -lt 3 ]; then sleep 10; fi
done
exit "$status"
