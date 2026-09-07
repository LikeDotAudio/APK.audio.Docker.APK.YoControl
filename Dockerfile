# APK:DOCKERS/APK:Yo — Rust backend service for the APK.audio bus

# ---------- Build Stage ----------
FROM rust:1.85-bookworm AS builder

WORKDIR /usr/src/apk-yo

# Copy dependency manifests first for build caching
COPY Cargo.toml Cargo.toml

# Create dummy main.rs to build dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release
RUN rm -f target/release/deps/apk_yo*

# Copy actual source code
COPY src src

# Build application binary
RUN cargo build --release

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
