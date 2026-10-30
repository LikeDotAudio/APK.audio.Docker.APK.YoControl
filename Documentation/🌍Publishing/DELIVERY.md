# Delivery — CONTROL.YoControl

| | |
|---|---|
| **Source** | this repo, https://github.com/LikeDotAudio/APK.audio.Docker.APK.YoControl.git, submodule at `PODS/POD.THIN/CONTROL.YoControl`; crate `apk-yo` with its own `Cargo.lock`, depending by path on `apkaudio-contracts` (spelled `PODS/POD.THICK/NODE.BareMetal/SRC/contracts/rust`, the runner's path) and `apk-plugin-runner` (`PODS/POD.THICK/DISCOVERY.Engine/SRC/RUNNER`) |
| **Built by** | `Docker/Dockerfile` with the monorepo root as context (`Docker/docker-compose.yml`): copies `contracts/rust` and `contracts/tokens` to `NODE.BareMetal/SRC/contracts/`, the runner and its workspace manifest, and this repo's `SRC/`; `cargo build --release --locked` on `rust:1.94-bookworm`, runtime `debian:bookworm-slim` with `apk-yo` and `apk-plugin-health` |
| **Container** | `apk-yo`, `network_mode: host`, `restart: unless-stopped`, logs on the `apk-audio-logs` volume (`/logs/apk-yo`), room histories on the `apk-yo-state` volume (`/state/history`), healthcheck `apk-plugin-health` |
| **Lands** | the node it is brought up on: port 8150 (WebSocket + debug page) and the pod broker. No public URL |
| **Image** | built locally; not pushed to a registry, not baked into any other image |

## Test

```bash
cd PODS/POD.THIN/CONTROL.YoControl/SRC
cargo test        # 79 tests, no broker
```

A bus check by hand: run `apk-yo` against a private `mosquitto` on a spare port and publish to
`APK.audio/Yo/chat/input/<room>`; `incoming/state` should read `listening`, `incoming/api` should be retained, and
`engaged` on `outgoing/selftest` then `self` on `outgoing/selftest_run` should put `pass` on `incoming/selftest_result`.
`Documentation/🧩Manual and Artifacts/SMOKE.md` is written by `.apk.scripts/smoke.py`.

## Not automated

- No CI workflow; nothing builds the image or runs the tests on push.
- DockTor's description of `apk-yo` (`PODS/POD.manager/MANAGER.Docktor/K8/purpose.sh`) still names port 8080.
- Bringing the stack up (`PODS/POD.manager/MANAGER.Docktor/K8/up-stack.sh CONTROL.YoControl` — a DockTor stack because the compose file carries `name: apk-audio`), pushing the submodule and bumping the root pointer (`.apk.scripts/deploy_all.py`) are by hand.
