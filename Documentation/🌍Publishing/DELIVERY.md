# Delivery — CONTROL.YoControl

| | |
|---|---|
| **Source** | this repo, https://github.com/LikeDotAudio/APK.audio.Docker.APK.YoControl.git, submodule at `PODS/POD.THIN/CONTROL.YoControl`; crate `apk-yo` with its own `Cargo.lock`, depending on `contracts/rust` (monorepo root) by path |
| **Built by** | `Docker/Dockerfile` with the monorepo root as context (`Docker/docker-compose.yml`): copies `contracts/rust`, `contracts/tokens` and this repo's `SRC/`, `cargo build --release --locked` on `rust:1.94-bookworm`, runtime `debian:bookworm-slim` with one binary |
| **Container** | `apk-yo`, `network_mode: host`, `restart: unless-stopped`, logs on the `apk-audio-logs` volume (`/logs/apk-yo`) |
| **Lands** | the node it is brought up on: port 8150 (WebSocket + debug page) and the pod broker. No public URL |
| **Image** | built locally; not pushed to a registry, not baked into any other image |

## Test

```bash
cd PODS/POD.THIN/CONTROL.YoControl/SRC
cargo test        # 76 tests, no broker
```

A bus check by hand: run `apk-yo` against a private `mosquitto` on a spare port and publish to
`APK.audio/Yo/chat/input/<room>`; `incoming/state` should read `listening`.
`Documentation/🧩Manual and Artifacts/SMOKE.md` is written by `.apk.scripts/smoke.py`.

## Not automated

- No CI workflow; nothing builds the image or runs the tests on push.
- DockTor's description of `apk-yo` (`PODS/POD.manager/MANAGER.Docktor/K8/purpose.sh`) still names port 8080.
- Bringing the stack up (`PODS/POD.manager/MANAGER.Docktor/K8/up-stack.sh CONTROL.YoControl` — a DockTor stack because the compose file carries `name: apk-audio`), pushing the submodule and bumping the root pointer (`.apk.scripts/deploy_all.py`) are by hand.
