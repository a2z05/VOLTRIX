# Architecture and compatibility notes

## Manager differences

**KernelSU:** module UI lives in `webroot/index.html`. Its manager hosts the page in a WebView and exposes a JavaScript API; UI assets are built from `ui/` and copied to both `module/webroot/` and the companion APK. KernelSU takes care of permissions/SELinux labels for `webroot`; do not recursively chmod it after installation.

**Magisk:** its documented module contract is `module.prop`, boot scripts, optional `action.sh`, optional systemless files. The Action button executes `action.sh`; it does not expose KernelSU's in-manager webroot API. The action script therefore launches the small companion WebView app.

## Android 17

Background activity launch protections are stronger for apps targeting API 37. VOLTRIX therefore uses a heads-up notification and PendingIntent actions. It deliberately avoids an unsolicited Activity launch, full-screen intent, accessibility overlay or foreground service. The app asks for `POST_NOTIFICATIONS` at first open on Android 13+. If denied, popup UX is unavailable but the Rust charging engine remains independent.

## Rust on Android

`aarch64-linux-android` is a supported Rust target (Tier 2, `std` supported, ELF output). Cross-compilation uses the Android NDK clang linker. This project targets ARM64 initially, which matches the supported device class; additional ABIs can be added in CI.

## Event-driven model

The daemon opens a netlink kobject uevent socket, binds to group 1 and waits using `poll(2)` indefinitely. The only other descriptors are `signalfd` for stop/reload and `timerfd` for slow/night deadlines. There is no interval-based charger or temperature scan. A read-only startup snapshot handles boot with a charger already attached. The settings UI reads status on open, after a setting change, or on explicit manual refresh; it does not run a refresh timer.

## Writes and rollback

All control paths are explicit values in the device map. The writer validates the path under `/sys/class/power_supply` or `/sys/devices`, reads the previous value, writes the requested value, verifies readback and attempts rollback on mismatch. An empty path means no write. Current overrides also require an explicit max-current ceiling and selected unit. The engine does not disable vendor thermal protection.

The companion project uses `compileSdk = 37` / `targetSdk = 37`; Android 17 requires a sufficiently recent Android Gradle Plugin. The current build pins AGP 9.4.0 with Gradle 9.6.0.

The sysfs writer rejects paths containing thermal/cooling/temperature identifiers and profile application pre-validates all nodes, captures old values, then rolls back earlier writes if a later profile write fails.
