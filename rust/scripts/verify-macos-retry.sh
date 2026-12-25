#!/usr/bin/env bash
# Runs the Mac desktop check and tries again, at most three times in all, when the only thing it
# found is the late Full screen toolbar (docs/known-gaps.md, KG-21). Every late try leaves a warning
# on the workflow run. The last try's pictures are in <out>, those of earlier late tries in
# <out>/late-toolbar-<try>. Any other failure fails at once, and so does a third late toolbar.
# Usage: verify-macos-retry.sh <verify-macos program> <app program> <out folder>
set -uo pipefail

check=$1 app=$2 out=$3
late='  - Full screen reuses a scaled Compact scene instead of repainting the toolbar and camera'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

for try in 1 2 3; do
  "$check" --exe "$app" --out "$out" 2>&1 | tee "$work/log"
  status=${PIPESTATUS[0]}
  if [ "$status" -eq 0 ]; then break; fi
  found=$(sed -n '/verification FAILED:$/,/^--- app output ---$/p' "$work/log" | grep '^  - ' | sort -u)
  if [ "$status" -ne 1 ] || [ "$found" != "$late" ]; then break; fi
  echo "::warning title=Late Full screen toolbar (KG-21)::Try $try of 3 saw the Full screen toolbar late."
  if [ "$try" -lt 3 ]; then mv "$out" "$work/late-toolbar-$try"; fi
done

mkdir -p "$out"
for kept in "$work"/late-toolbar-*; do
  if [ -d "$kept" ]; then mv "$kept" "$out/"; fi
done
exit "$status"
