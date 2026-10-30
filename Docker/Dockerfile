# APK:PODS/APK:Yo — Rust backend service for the APK.audio bus

# ---------- Build Stage ----------
# 1.94, what every other Rust stack here pins and what the committed Cargo.lock
# was resolved by. It was 1.85, and that only became visible once the lock was
# copied in and --locked forbade re-resolving around it (icu_properties_data
# requires rustc 1.88). A base older than the lock does not fail loudly without
# --locked — it silently builds a different dependency set.
FROM rust:1.94-bookworm AS builder

# THE CONTEXT IS THE MONOREPO ROOT (compose `context: ../../../..`), because the
# crate depends on `apkaudio-contracts` by path (`../../../../contracts/rust`,
# LOOSE-control-yocontrol-main). Both are copied to the paths they have in a
# checkout, so that relative path resolves here exactly as it does there. The
# root .dockerignore trims the context (target/, node_modules, .git).
WORKDIR /build
COPY ["contracts/rust", "contracts/rust"]
# The crate include_str!s its tokens (`../../tokens/brand.json`), as the plugin
# image's Dockerfile copies them beside it.
COPY ["contracts/tokens", "contracts/tokens"]

# The manifest AND THE LOCK. Without Cargo.lock in the context the builder
# re-resolves every dependency at image build time, so the committed lock
# describes a build that never happened and two images from one commit a month
# apart are two different programs.
#
# ⚠️ `src/` IS NOT THE SOURCE. src/main.rs mounts all seven stages with
#    `#[path = "../NNN_stage_name/mod.rs"]`, so the stage folders are compilation
#    units BESIDE src/ rather than inside it. The whole SRC/ is copied (its
#    READMEs and 010's nlp_fixtures.json ride into the BUILDER only; the
#    runtime image copies one file). `www` is compiled in by web_ui.rs.
#
# NO DEPENDENCY-CACHE LAYER, and its absence is deliberate: a dummy main never
# sees the seven stage folders. If this build gets slow, use a cache mount.
COPY ["PODS/POD.THIN/CONTROL.YoControl/SRC", "PODS/POD.THIN/CONTROL.YoControl/SRC"]
WORKDIR /build/PODS/POD.THIN/CONTROL.YoControl/SRC

# --locked: build the resolution Cargo.lock names, or fail saying so. Without it
# the copy above is only half kept — the lock is copied in and then allowed to be
# rewritten by the build it was supposed to pin.
RUN cargo build --release --locked

# ---------- Runtime Stage ----------
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /build/PODS/POD.THIN/CONTROL.YoControl/SRC/target/release/apk-yo /usr/local/bin/apk-yo

ENV RUST_LOG=info \
    MQTT_HOST=localhost \
    MQTT_PORT=1883 \
    MQTT_CLIENT_ID=apk-yo-agent
# No TOPIC_* variables: nothing reads them. Topics are compiled constants in
# SRC/000_inputs/mod.rs and SRC/100_outputs/mod.rs.

# WS_PORT, default 8150 (inputs_000::WS_PORT_DEFAULT) — not 8080, Storage-Portal's.
EXPOSE 8150

ENTRYPOINT ["/usr/local/bin/apk-yo"]

