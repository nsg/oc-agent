#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)"
MARKER="$REPO_ROOT/.push-request"

if [ ! -f "$MARKER" ]; then
    exit 0
fi

echo "Push request found, pushing..."
if git -C "$REPO_ROOT" push; then
    rm -f "$MARKER"
    echo "Push succeeded, marker removed."
else
    echo "Push failed, marker kept." >&2
    exit 1
fi
