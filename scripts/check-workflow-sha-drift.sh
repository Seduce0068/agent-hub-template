#!/usr/bin/env bash
# Monitor Seduce0068/workflows reusable-workflow SHA pin consistency and drift.
# Default (offline): verifies every Seduce0068/workflows pin in .github/workflows/*.yml
#   is a full 40-hex commit SHA and that all pins match each other.
# --remote: additionally queries GitHub via `gh api` to check if the pinned SHA
#   has drifted behind Seduce0068/workflows@master.
set -euo pipefail

REMOTE_CHECK=0
for arg in "$@"; do
  case "$arg" in
    --remote) REMOTE_CHECK=1 ;;
    -h|--help)
      echo "Usage: $0 [--remote]"
      exit 0
      ;;
    *)
      echo "error: unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$script_dir" rev-parse --show-toplevel)"
cd "$root"

unpinned="$(grep -RhoE 'Seduce0068/workflows/\.github/workflows/[^[:space:]@#"'"'"']+' .github/workflows/ || true)"
pins="$(grep -RhoE 'Seduce0068/workflows/\.github/workflows/[^[:space:]@#"'"'"']+@[^[:space:]#"'"'"']+' .github/workflows/ || true)"
if [[ -n "$unpinned" ]]; then
  unpinned_count="$(printf '%s\n' "$unpinned" | wc -l)"
  pinned_count="$(if [[ -n "$pins" ]]; then printf '%s\n' "$pins" | wc -l; else echo 0; fi)"
  if [[ "$unpinned_count" -ne "$pinned_count" ]]; then
    echo "[workflow-sha-drift][ERROR] unpinned Seduce0068/workflows reference detected (missing @<sha>)" >&2
    exit 1
  fi
fi
if [[ -z "$pins" ]]; then
  echo "[workflow-sha-drift] no Seduce0068/workflows pins found"
  exit 0
fi

seen_shas=""
bad_pins=0
while IFS= read -r ref; do
  sha="${ref##*@}"
  if [[ ! "$sha" =~ ^[0-9a-f]{40}$ ]]; then
    echo "[workflow-sha-drift][ERROR] non-SHA pin detected: $ref" >&2
    bad_pins=1
  else
    seen_shas="${seen_shas}${sha}"$'\n'
  fi
done <<< "$pins"

if [[ "$bad_pins" -ne 0 ]]; then
  exit 1
fi

unique_shas="$(printf '%s' "$seen_shas" | sed '/^$/d' | sort -u)"
unique_count="$(printf '%s\n' "$unique_shas" | sed '/^$/d' | wc -l | tr -d ' ')"
if [[ "$unique_count" -gt 1 ]]; then
  echo "[workflow-sha-drift][ERROR] inconsistent Seduce0068/workflows SHA pins across .github/workflows/:" >&2
  printf '%s\n' "$unique_shas" | sed '/^$/d' | sed 's/^/  /' >&2
  exit 1
fi

pinned_sha="$(printf '%s\n' "$unique_shas" | sed '/^$/d' | head -n 1)"
echo "[workflow-sha-drift] local pins consistent: $pinned_sha"

if [[ "$REMOTE_CHECK" -eq 1 ]]; then
  if ! command -v gh >/dev/null 2>&1; then
    echo "[workflow-sha-drift][ERROR] --remote requires gh CLI" >&2
    exit 2
  fi
  upstream_sha="$(gh api repos/Seduce0068/workflows/git/ref/heads/master --jq '.object.sha')"
  if [[ ! "$upstream_sha" =~ ^[0-9a-f]{40}$ ]]; then
    echo "[workflow-sha-drift][ERROR] invalid upstream SHA from GitHub API: ${upstream_sha:-<empty>}" >&2
    exit 1
  fi
  if [[ "$pinned_sha" != "$upstream_sha" ]]; then
    echo "[workflow-sha-drift][DRIFT] pinned=$pinned_sha upstream(master)=$upstream_sha" >&2
    exit 1
  fi
  echo "[workflow-sha-drift] up to date with Seduce0068/workflows@master ($upstream_sha)"
fi
