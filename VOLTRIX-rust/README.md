# VOLTRIX 2.0.1 — Rust-first rewrite

This repository is a **Rust-first implementation baseline** for the next VOLTRIX architecture. The daemon, profile state machine, sysfs access layer, CLI, configuration migration and event loop are Rust. The Android companion contains only the Android SDK edge: notification permission/channel creation, notification action handling and a WebView bridge. The actual settings UI is shared HTML/CSS/JS.

## Architecture

- `voltrixd` — persistent ARM64 Rust daemon, listening to `NETLINK_KOBJECT_UEVENT` (`SUBSYSTEM=power_supply`) and `timerfd`. It does not poll charger state.
- `voltrixctl` — validated command-line control surface used by KernelSU WebUI and the popup APK.
- `module/webroot` — KernelSU WebUI assets. KernelSU requires `webroot/index.html`; the bundled `kernelsu` 3.3.x JavaScript API runs the allowlisted Rust CLI.
- `popup-app` — small Android app that embeds the same web assets and creates a heads-up notification with 67W / Normal / Slow actions. The Activity opens only after the user taps the notification or launcher.
- Magisk uses `service.sh` and `action.sh`; its official module interface does not provide KernelSU's embedded module WebUI. Its action button opens the companion WebView UI.

## Important safety boundary

The port now carries forward the exact control paths and current requests found in the supplied original VOLTRIX source: `battery/constant_charge_current` (µA) and `qcom-battery/input_suspend` (charge-limit stop/resume). Current requests are gated to identified PD/DCP/SDP/QC charger types; Samsung/AFC and unknown negotiation are left alone. Profile defaults preserve the original 13,400 / 5,000 / 1,500 mA requests, subject to the kernel accepting them. The old charge-level node is written only if the previous VOLTRIX calibration file (`/data/adb/voltrix/level_calibration`) contains a known `zero_is_fast` or `sixteen_is_fast` result. Rust does not repeat the old active current-sampling calibration; without that record it skips the level write rather than risk inverting fast/slow behavior. Thermal-removal and vendor-throttle overrides are intentionally not ported: kernel/vendor thermal protections remain enabled. The `67W` label is a profile name, not a promise to force 67 W; the charger, BMS, cable, temperature policy and vendor firmware still determine the real input power.

The old VOLTRIX `charge.sh`/device mapping was not present in the workspace used for this rewrite, so this baseline does not claim to be a line-by-line hardware port. It preserves the intended Rust architecture and a safe extension point; the exact device-specific write map must be ported and validated from the original module before enabling writes.

## Build

Requirements: Rust stable, Android NDK LTS, Android SDK/Gradle, Node.js + npm.

```bash
# Build Rust daemon + CLI for ARM64 Android
ANDROID_NDK_HOME="$ANDROID_NDK_HOME" bash scripts/build-rust.sh

# Bundle one shared WebUI for KernelSU and the APK
cd ui && npm install && npm run build && cd ..

# Build the small Android 17 popup/WebView bridge and package the module
gradle -p popup-app :app:assembleDebug
bash scripts/package-module.sh
```

GitHub Actions runs the ARM64 Rust build, popup APK build and module ZIP packaging. The generated module ZIP is `VOLTRIX-2.0.1-rust.zip`.

## Install / first run

1. Install the module ZIP through Magisk or KernelSU.
2. Install/open `popup-app.apk` from the release asset once; grant notification permission. The APK is the popup/WebView bridge only, not the charging engine.
3. Open VOLTRIX from KernelSU's module WebUI or the Magisk module Action button.
4. Run `voltrixctl diagnose` before configuring any hardware mapping.
5. Run `voltrixctl diagnose`; check the current node availability and readback behavior before relying on Fast or charge-limit controls. The original charge-level direction is reused only when its saved calibration file exists.

## Commands

```sh
/data/adb/modules/voltrix/bin/voltrixctl status --json
/data/adb/modules/voltrix/bin/voltrixctl diagnose
/data/adb/modules/voltrix/bin/voltrixctl set-profile fast
/data/adb/modules/voltrix/bin/voltrixctl set-profile normal
/data/adb/modules/voltrix/bin/voltrixctl set-profile slow
/data/adb/modules/voltrix/bin/voltrixctl set-slow-duration 4
/data/adb/modules/voltrix/bin/voltrixctl set-charge-limit 80
```

`slow` restores the previous profile after the selected duration (default 4 hours). `status` and `diagnose` are read-only.

## Event behavior

- At daemon start: one initial reconciliation, to handle a charger that was already connected before boot completed.
- At power-supply uevent: read current state and apply only on connect / meaningful battery-capacity events.
- On config change: CLI sends SIGHUP to the daemon; no periodic watcher is involved.
- On slow/night deadline: a kernel `timerfd` wakes the daemon exactly for the deadline.
- The popup bridge is optional. If the APK is absent or notification permission is denied, charging control still works and the event is logged. The settings page itself does not run a background refresh timer: it reads once when opened and on manual refresh or after a setting change.

## Android 17 popup policy

The app does not use a full-screen intent or launch an Activity directly from the background. It posts a high-importance notification with three quick actions. Tapping the notification opens the full chooser UI. Android 13+ notification permission must be granted by opening the companion once.

## Current porting status

Implemented in this baseline: Rust config + safe legacy scalar migration, event-driven netlink loop, timerfd deadline handling, supply snapshot, profile CLI, verified sysfs writes, charge limit hysteresis, KernelSU UI source, Magisk action entry, WebView popup companion and CI packaging.

Still device-validation blockers: verify these nodes are present and writable on the target Poco X6 ROM, confirm driver readback and actual current negotiation, port charge-level direction only with a non-destructive validated method, full parity for proprietary vendor modes, and end-to-end testing on Magisk + KernelSU + Android 17. Current requests and charge-limit control are enabled only when the exact original nodes exist and pass validation; charge-level writes remain disabled without the old calibration record.

The CI artifact currently uses the Android debug signing key so it can be installed directly for testing. Use a stable private release keystore before publishing production APK updates; otherwise a new CI runner can produce a different debug signature.
