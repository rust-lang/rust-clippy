#!/usr/bin/env bash
set -euo pipefail

real_rustc=$1
shift

crate_name=
previous=
for argument in "$@"; do
    if [[ $previous == --crate-name ]]; then
        crate_name=$argument
        break
    fi
    previous=$argument
done

if [[ $crate_name == "${CAPTURE_CRATE:-}" ]]; then
    temporary="${CAPTURE_ARGS}.tmp.$$"
    printf '%s\0' "$real_rustc" "$@" > "$temporary"
    mv "$temporary" "$CAPTURE_ARGS"
fi

exec "$real_rustc" "$@"
