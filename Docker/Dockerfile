# APK:PODS/APK:Yo — Rust backend service for the APK.audio bus

# ---------- Build Stage ----------
# 1.94, what every other Rust stack here pins and what the committed Cargo.lock
# was resolved by. It was 1.85, and that only became visible once the lock was
# copied in and --locked forbade re-resolving around it (icu_properties_data
# requires rustc 1.88). A base older than the lock does not fail loudly without
# --locked — it silently builds a different dependency set.
FROM rust:1.94-bookworm AS builder

# THE CONTEXT IS THIS REPOSITORY (compose `context: ..`). The runner and the
# contracts come from APK.plugin.SDK by tag (`SRC/Cargo.toml`, `sdk-v0.5`),
# fetched by cargo like any crates.io dependency, so nothing from another
# repository is copied in and `git archive HEAD` of this repo builds the image.
WORKDIR /build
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
COPY ["SRC", "/build/SRC"]
WORKDIR /build/SRC

# --locked: build the resolution Cargo.lock names, or fail saying so. Without it
# the copy above is only half kept — the lock is copied in and then allowed to be
# rewritten by the build it was supposed to pin.
RUN cargo build --release --locked \
 && cargo build --release --locked -p apk-plugin-runner --bin apk-plugin-health
# The second line builds the runner's own health probe from the SAME locked
# resolution: a dependency's binaries are not built for a dependent.

# ---------- Runtime Stage ----------
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /build/SRC/target/release/apk-yo /usr/local/bin/apk-yo
# The runner's health probe: is the tick's timestamp in /tmp recent.
COPY --from=builder /build/SRC/target/release/apk-plugin-health /usr/local/bin/apk-plugin-health

ENV RUST_LOG=info \
    MQTT_HOST=localhost \
    MQTT_PORT=1883 \
    MQTT_CLIENT_ID=apk-yo-agent
# No TOPIC_* variables: nothing reads them. Topics are compiled constants in
# SRC/000_inputs/mod.rs and SRC/100_outputs/mod.rs.

# NO EXPOSE: the WebSocket / debug page is off unless WS_PORT is set (house
# rule: no port per plugin, AES67 the one exception). A bench that opts in uses
# WS_PORT=8150 (inputs_000::WS_PORT_DEFAULT) — not 8080, Storage-Portal's.

ENTRYPOINT ["/usr/local/bin/apk-yo"]

