# Smoke test — CONTROL.YoControl

Is `CONTROL.YoControl` deployed? Written by `.apk.scripts/smoke.py` from the module's own shape; what each check means is in that script's header.

← [Wiki home](../README.md)

**❌ FAIL** — 1/2 checks, since 2026-10-30 12:51 EDT

| Check | Target | Result | Detail |
|---|---|---|---|
| pushed | [APK.audio.Docker.APK.YoControl](https://github.com/LikeDotAudio/APK.audio.Docker.APK.YoControl.git) | ✅ | HEAD is on origin |
| container | `apk-yo` | ❌ | not on this machine |

Re-run: `python3 .apk.scripts/smoke.py PODS/POD.THIN/CONTROL.YoControl`

<!-- smoke:sig 3c6b90814293 since 2026-10-30 12:51 EDT -->
