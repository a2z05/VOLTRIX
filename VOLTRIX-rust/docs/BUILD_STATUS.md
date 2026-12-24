# Build and validation status

Workspace: VOLTRIX 2.0.1 source port, checked 2026-12-23.

## Validated here

- POSIX shell syntax for module scripts and the recovery installer (`sh -n`).
- JavaScript syntax for the shared WebUI and build script (`node --check`).
- Android manifest XML parsing.
- Source archive layout and generated source ZIP.
- Original source behavior compared against `charge.sh`, `charger_watch.sh`, and installer defaults.

## Not validated here

- Rust compilation or tests: Cargo/rustc are not installed in this environment.
- ARM64 Android cross-compilation: Android NDK is not installed here.
- Popup APK compilation: Gradle/Android SDK are not installed here.
- Flash/install or runtime behavior on the Poco X6, Evolution X, Magisk, KernelSU, or Android 17.
- Actual accepted current values and the device's live charger negotiation.

The Rust port now includes the original current requests, original sysfs control paths, charger-type gating, the original 5% charge-limit hysteresis, prior level-calibration reuse, and night slow-cruise/final-hour scheduling. It deliberately does not disable vendor thermal protection or release vendor throttles. The old polling watcher is removed; the daemon listens for power-supply uevents and uses timerfd only for scheduled deadlines.

The delivered ZIP is source-only. The GitHub Actions workflow must build the ARM64 binaries and Android popup APK before `scripts/package-module.sh` can produce a flashable module ZIP.
