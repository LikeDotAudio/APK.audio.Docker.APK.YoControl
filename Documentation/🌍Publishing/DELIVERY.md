# Delivery — CONTROL.YoControl

| | |
|---|---|
| **Source** | this repo, https://github.com/LikeDotAudio/APK.audio.Docker.APK.YoControl.git, submodule at `PODS/POD.THIN/CONTROL.YoControl`; crate `apk-yo` with its own `Cargo.lock`, taking `apkaudio-contracts` and `apk-plugin-runner` from APK.plugin.SDK by tag `sdk-v0.9` (as the plugins do) |
| **Built by** | `Docker/Dockerfile` with this repository as context (`Docker/docker-compose.yml` `context: ..`, `.dockerignore`): copies `SRC/` only; `cargo build --release --locked` plus `cargo build --release --locked -p apk-plugin-runner --bin apk-plugin-health` (the runner's probe, same lock) on `rust:1.94-bookworm`, runtime `debian:bookworm-slim` with `apk-yo` and `apk-plugin-health` |
| **Container** | `apk-yo`, `network_mode: host`, `restart: unless-stopped`, logs on the `apk-audio-logs` volume (`/logs/apk-yo`), room histories on the `apk-yo-state` volume (`/state/history`), healthcheck `apk-plugin-health` |
| **Lands** | the node it is brought up on: the pod broker only. No port unless the bench sets `WS_PORT` (8150 by convention: WebSocket + debug page). No public URL |
| **Image** | built locally; not pushed to a registry, not baked into any other image |

## Test

```bash
cd PODS/POD.THIN/CONTROL.YoControl/SRC
cargo test --locked   # 85 tests, no broker (the same check .github/workflows/ci.yml runs via the SDK's plugin-ci.yml@sdk-v0.9)
```

A bus check by hand: run `apk-yo` against a private `mosquitto` on a spare port and publish to
`APK.audio/Yo/chat/input/<room>`; `incoming/state` should read `listening`, `incoming/api` should be retained, and
`engaged` on `outgoing/selftest` then `self` on `outgoing/selftest_run` should put `pass` on `incoming/selftest_result`.
`Documentation/🧩Manual and Artifacts/SMOKE.md` is written by `.apk.scripts/smoke.py`.

## Not automated

- `.github/workflows/ci.yml` runs only once this repository is pushed (the owner's step); nothing builds the image on push.
- DockTor's description of `apk-yo` (`PODS/POD.manager/MANAGER.Docktor/K8/purpose.sh`) describes a WebSocket server on 8150 as always on; it is now opt-in (handoff filed to MANAGER.Docktor).
- Bringing the stack up (`PODS/POD.manager/MANAGER.Docktor/K8/up-stack.sh CONTROL.YoControl` — a DockTor stack because the compose file carries `name: apk-audio`), pushing the submodule and bumping the root pointer (`.apk.scripts/deploy_all.py`) are by hand.

## Delivered from the 2026-10-30 audit

- **SDK by tag, own build context** — `SRC/Cargo.toml` takes `apkaudio-contracts` and `apk-plugin-runner` from APK.plugin.SDK `tag = "sdk-v0.5"` (no path deps, no `[[bin]]` compiled from another repo's file); the health probe is the runner's own binary built from the same lock (`cargo build --locked -p apk-plugin-runner --bin apk-plugin-health`). `Docker/Dockerfile` copies only `SRC/`, compose `context: ..`, new `.dockerignore`. `Cargo.lock` records the SDK git source (this also settles the contracts-0.2.0 lock-refresh handoff: a crate on the tag is unaffected until the next SDK tag). No local `.cargo/config.toml` patch on purpose — it would rewrite the lock to path packages the image cannot build. Verified: `cargo build --release --locked`, `cargo test --locked` (85 pass), `docker build -f Docker/Dockerfile .` (ok), `docker compose config -q` (ok).
- **Port 8150 decided: off unless asked** — per the house rule (no port per plugin; AES67 the one exception) the WebSocket / debug page binds only when `WS_PORT` is set (`000_inputs::ws_port_from`: unset/empty/`0`/`off` = none); compose passes `WS_PORT=${WS_PORT:-}`, the Dockerfile no longer `EXPOSE`s it, `Yo/status.ws_port` is `null` when off and `incoming/detail` says so. The chat is the bus, which is all the OS chat app speaks. Recorded in PRINCIPLES.md. Tested by `the_websocket_port_is_off_unless_asked`.
- **One Gui/Chat spelling, held to the contract** — `GLOBAL_CHAT_TOPIC`, `PRESENCE_PREFIX`, `SOS_PREFIX` live only in `000_inputs/mod.rs`; stage 100 re-exports them, stage 050's `TOPIC_GLOBAL_CHAT`/`TOPIC_SPEECH_SAY` copies are gone (it imports stage 1's and stage 100's). `gui_chat_topics_are_the_contracts` checks them against `apkaudio_contracts::topics::{GUI_ROOT, gui_seat}` (sdk-v0.5 has no `gui_chat_*` builders; name them at the next SDK tag), and `SOS_YO_TOPIC` against `gui_seat`.
- **Chat payloads built in stage 100, shapes pinned** — the presence seat (`format_presence_seat`), the WebSocket reply (`format_ws_chat_reply`) and YO's SOS (`format_yo_sos`) moved out of `src/main.rs`; tests `a_chat_reply_has_the_fields_the_os_chat_reads` and `a_presence_seat_has_the_fields_the_os_roster_reads` pin what `OS/Apps/Chat/room/chat-room.js` reads (kind/clientId/from{id,name,service,admin}/text/at; seat clientId/name/service/admin/state).
- **CI** — `.github/workflows/ci.yml` calls the SDK's `plugin-ci.yml@sdk-v0.5` (cargo test of `SRC/` on its own, clippy report, api shape, compose config); local single command `cd SRC && cargo test --locked`.
- **SDK tag `sdk-v0.7`** (9ea3ee4 → 466cb5a) — `SRC/Cargo.toml`, `Cargo.lock` and `.github/workflows/ci.yml` (`plugin-ci.yml@sdk-v0.7`). v0.7 has the `gui_chat_*` builders, and since 2026-10-31 (LOOSE-sdk-v07-adoptions) `gui_chat_topics_are_the_contracts` holds the stage-1 constants to `gui_chat_message`, `gui_chat_presence`, `gui_chat_presence_wildcard` and `gui_chat_sos`, and stage 100's `SOS_YO_TOPIC` to `gui_chat_sos`; `Docker/Dockerfile` no longer names a tag in its comment (it says "the tag `SRC/Cargo.toml` pins"). Verified 2026-10-31: `git archive HEAD`, extracted alone, `cd SRC && cargo test` 85 passed; after the adoption `cargo test --locked` 85 passed.
- **SDK `sdk-v0.9`** (PLAN-3432.01) — `SRC/Cargo.toml` takes the SDK at `tag = "sdk-v0.9"`; `.github/workflows/ci.yml` calls `plugin-ci.yml@sdk-v0.9`; `SRC/Cargo.lock` re-resolved minimally against GitHub. Verified 2026-10-31: the tree alone (`git archive`, no `.cargo` patch) against GitHub, `cargo test --workspace --locked` in `SRC` — 85 pass; one `apkaudio-contracts` in the lock.

## Delivered 2026-11-11 – 2026-11-12

From this repository's own commits (the commit message is the record):

- pin sdk-v2.4 (ROAD-3731: contracts 2.4.0 published) (`e404a0b`)
- wiki: lanes, README and smoke result refreshed (wiki.py + smoke.py) (`9108108`)

## Releases
- **Released `2.0.0`, tag `v2.0.0`** (2026-11-01, ROAD-3452, the owner's V2) — on `sdk-v2.0` (contracts 2.0.0); every manifest says 2.0.0; GitHub release `v2.0.0`.
