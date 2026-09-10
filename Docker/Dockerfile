# APK:DOCKERS/APK:Yo — Rust backend service for the APK.audio bus

# ---------- Build Stage ----------
# 1.94, which is what every other Rust stack in this repository pins and what
# the committed `Cargo.lock` was resolved by. It was 1.85, and that only became
# visible once the lock was copied in and `--locked` forbade re-resolving around
# it: the build then stopped with `icu_properties_data@2.3.0 requires rustc
# 1.88`. A base image older than the lock does not fail loudly without
# `--locked` — it silently builds a different dependency set from the one the
# repository tests. PLAN-952.01.
FROM rust:1.94-bookworm AS builder

WORKDIR /usr/src/apk-yo

# The manifest AND THE LOCK. Without `Cargo.lock` in the context the builder
# re-resolves every dependency at image build time, so the lock file committed
# beside this one describes a build that never happened and two images built
# from one commit a month apart are two different programs. PLAN-952.01.
COPY Cargo.toml Cargo.toml
COPY Cargo.lock Cargo.lock

# NO DEPENDENCY-CACHE LAYER, and its absence is deliberate. There was one: a
# dummy `src/main.rs` holding `fn main() {}`, built first to warm the dependency
# cache and then overwritten by the real source. It could not do its job here —
# the real crate is six stage folders the dummy layer never saw, so the warm
# build compiled an empty main against the same dependency set and the real
# build failed one step further down, with the trick standing between the reader
# and the reason. A caching layer that cannot cache the thing it is in front of
# buys nothing and hides a failure. If this build gets slow, the fix is a cache
# mount, not a fake crate.

# Copy actual source code.
#
# `src/` IS NOT THE SOURCE. `src/main.rs` mounts all six stages with
# `#[path = "../NN_Stage_Name/mod.rs"]`, so the stage folders are compilation
# units that live BESIDE `src/` rather than inside it, and a build context that
# copies only `src` cannot compile at all:
#
#     error: couldn't read `src/../01_User_Interface_and_Input_Collection/mod.rs`:
#            No such file or directory (os error 2)
#
# That was this image's state until 2026-09-10 -- reproduced by copying the
# manifest and `src/` alone into an empty directory and running `cargo check`. Six explicit lines rather than a wildcard: `COPY 0*/ ./` FLATTENS its
# sources into the destination and would lose the very folder names `#[path]`
# names. PLAN-942.01.
#
# The stage folders also carry a `handler.py` and a `README.md` each. Both ride
# along into the BUILDER and neither reaches the runtime image, which copies one
# file -- the binary. The Python half is the readable statement of each stage's
# contract, held against the Rust by `SRC/stage_parity.py`; it is not something
# the container runs. `SRC/README.md` says so.
COPY src src
COPY 01_User_Interface_and_Input_Collection 01_User_Interface_and_Input_Collection
COPY 02_Preprocessing_and_NLP 02_Preprocessing_and_NLP
COPY 03_Context_Assembly_and_RAG 03_Context_Assembly_and_RAG
COPY 04_Orchestration_and_Decision_Engine 04_Orchestration_and_Decision_Engine
COPY 05_Tool_Execution_and_Integration 05_Tool_Execution_and_Integration
COPY 06_Core_Reasoning_and_Response_LLM 06_Core_Reasoning_and_Response_LLM

# Build application binary.
#
# --locked: build the resolution `Cargo.lock` names, or fail saying so. Without
# it the flag above is only half kept — the lock is copied in and then allowed
# to be rewritten by the build it was supposed to pin.
RUN cargo build --release --locked

# ---------- Runtime Stage ----------
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /usr/src/apk-yo/target/release/apk-yo /usr/local/bin/apk-yo

ENV RUST_LOG=info \
    MQTT_HOST=localhost \
    MQTT_PORT=1883 \
    MQTT_CLIENT_ID=apk-yo-agent \
    TOPIC_LISTEN=APK.audio/Yo/commands/# \
    TOPIC_PUBLISH=APK.audio/Yo/status

ENTRYPOINT ["/usr/local/bin/apk-yo"]
