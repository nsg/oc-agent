#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)"
MARKER="$REPO_ROOT/.push-request"

if ! command -v inotifywait &>/dev/null; then
    echo "inotifywait not found. Install inotify-tools." >&2
    exit 1
fi

echo "Watching for $MARKER ..."

# Handle marker if it already exists at startup
if [ -f "$MARKER" ]; then
    echo "Push request found, pushing..."
    if git -C "$REPO_ROOT" push; then
        rm -f "$MARKER"
        echo "Push succeeded, marker removed."
    else
        echo "Push failed, marker kept." >&2
    fi
fi

while inotifywait -qq -e create -e moved_to "$REPO_ROOT"; do
    if [ -f "$MARKER" ]; then
        echo "Push request found, pushing..."
        if git -C "$REPO_ROOT" push; then
            rm -f "$MARKER"
            echo "Push succeeded, marker removed."
        else
            echo "Push failed, marker kept." >&2
        fi
    fi
done
