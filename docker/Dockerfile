FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        curl \
        git \
        linux-tools-common \
        linux-tools-generic \
        python3 \
    && apt-get clean \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup
ENV CARGO_HOME=/opt/cargo
ENV PATH=/opt/cargo/bin:${PATH}

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none \
    && rustup toolchain install nightly-2026-10-01 --profile minimal \
        --component cargo \
        --component llvm-tools \
        --component rust-src \
        --component rust-std \
        --component rustc \
        --component rustc-dev \
        --component rustfmt \
    && chmod -R a+rX /opt/cargo /opt/rustup

# Ubuntu's perf launcher expects the container kernel version. Use the
# installed binary directly so it can profile the host kernel instead.
RUN perf_path=$(find /usr/lib/linux-tools -name perf | head -n 1) \
    && perf_path=$(readlink -f "$perf_path") \
    && test -x "$perf_path" \
    && ln -s "$perf_path" /usr/local/bin/perf

ENV DEBIAN_FRONTEND=
