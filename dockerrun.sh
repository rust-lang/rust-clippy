#!/bin/sh
set -eu

IMAGE=${IMAGE:-$USER/598ape-clippy}

docker run --rm -u "$(id -u):$(id -g)" \
  --cap-add PERFMON --security-opt seccomp=unconfined \
  -e HOME=/tmp -e CARGO_HOME=/tmp/cargo -e RUSTUP_HOME=/opt/rustup \
  -v "$PWD:/host" -w /host "$IMAGE" "$@"
