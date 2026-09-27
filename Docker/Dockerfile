# APK:PODS/APK:Yo — Rust backend service for the APK.audio bus

# ---------- Build Stage ----------
# 1.94, what every other Rust stack here pins and what the committed Cargo.lock
# was resolved by. It was 1.85, and that only became visible once the lock was
# copied in and --locked forbade re-resolving around it (icu_properties_data
# requires rustc 1.88). A base older than the lock does not fail loudly without
# --locked — it silently builds a different dependency set.
FROM rust:1.94-bookworm AS builder

WORKDIR /usr/src/apk-yo

# The manifest AND THE LOCK. Without Cargo.lock in the context the builder
# re-resolves every dependency at image build time, so the committed lock
# describes a build that never happened and two images from one commit a month
# apart are two different programs.
COPY Cargo.toml Cargo.toml
COPY Cargo.lock Cargo.lock

# NO DEPENDENCY-CACHE LAYER, and its absence is deliberate. There was one — a
# dummy src/main.rs built first to warm the cache — and it could not do its job
# here: the real crate is six stage folders the dummy layer never saw, so the
# warm build compiled an empty main and the real build failed one step further
# down with the trick standing between the reader and the reason. If this build
# gets slow, the fix is a cache mount, not a fake crate.

# ⚠️ `src/` IS NOT THE SOURCE. src/main.rs mounts all six stages with
#    `#[path = "../NN_Stage_Name/mod.rs"]`, so the stage folders are compilation
#    units BESIDE src/ rather than inside it, and a context copying only `src`
#    cannot compile at all:
#      error: couldn't read `src/../01_User_Interface_and_Input_Collection/mod.rs`
#    Six explicit lines rather than a wildcard: `COPY 0*/ ./` FLATTENS its
#    sources and would lose the very folder names #[path] names.
# The stage folders also carry a handler.py and a README.md each. Both ride into
# the BUILDER and neither reaches the runtime image, which copies one file. The
# Python half is the readable statement of each stage contract, held against the
# Rust by SRC/stage_parity.py; it is not something the container runs.
COPY src src
COPY www www
COPY 000_inputs 000_inputs
COPY 010_preprocessing_and_nlp 010_preprocessing_and_nlp
COPY 020_context_assembly_and_rag 020_context_assembly_and_rag
COPY 030_orchestration_and_decision_engine 030_orchestration_and_decision_engine
COPY 040_tool_execution_and_integration 040_tool_execution_and_integration
COPY 050_core_reasoning_and_response_llm 050_core_reasoning_and_response_llm
COPY 100_outputs 100_outputs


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

COPY --from=builder /usr/src/apk-yo/target/release/apk-yo /usr/local/bin/apk-yo

ENV RUST_LOG=info \
    MQTT_HOST=localhost \
    MQTT_PORT=1883 \
    MQTT_CLIENT_ID=apk-yo-agent
# No TOPIC_* variables: nothing reads them. Topics are compiled constants in
# SRC/000_inputs/mod.rs and SRC/100_outputs/mod.rs.

EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/apk-yo"]

