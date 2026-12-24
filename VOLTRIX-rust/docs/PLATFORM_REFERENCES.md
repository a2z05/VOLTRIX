# Platform references used for VOLTRIX 2.0

Checked: 2026-12-23.

## KernelSU

- [Module guide](https://github.com/tiann/KernelSU/blob/main/website/docs/guide/module.md): `module.prop`, boot scripts, `action.sh`, module metadata and manager behavior.
- [Module WebUI guide](https://github.com/tiann/KernelSU/blob/main/website/docs/guide/module-webui.md): the `webroot/index.html` entry point, manager-hosted WebView, and the `kernelsu` JavaScript package.
- [KernelSU JavaScript library](https://github.com/tiann/KernelSU/blob/main/js/README.md): `exec()` is asynchronous and returns `{ errno, stdout, stderr }`.
- [kernelsu on npm](https://www.npmjs.com/package/kernelsu): build dependency used by the shared WebUI.

## Magisk

- [Magisk developer guides](https://topjohnwu.github.io/Magisk/guides.html): module layout, `service.sh`, `uninstall.sh`, `action.sh`, and recovery installer structure.

Magisk's documented module interface does not provide KernelSU's embedded module WebUI. VOLTRIX therefore uses one shared frontend and a small WebView companion to host it for Magisk.

## Android 17 / notifications

- [Android 17 behavior changes](https://developer.android.com/about/versions/17/behavior-changes-17): API 37 background-activity-launch hardening and safer handling of `IntentSender` activity starts.
- [Notification runtime permission](https://developer.android.com/develop/ui/compose/notifications/notification-permission): Android 13+ `POST_NOTIFICATIONS` permission and user-granted notification delivery.
- [Android Gradle Plugin compatibility](https://developer.android.com/build/releases/gradle-plugin): API 37 toolchain compatibility.

The companion targets API 37. It posts a normal high-importance notification with three user-tapped actions rather than trying to launch a screen from the background. Whether Android displays a heads-up banner still depends on channel settings, notification permission, and the ROM's notification policy.

## Rust on Android

- [Rust Android platform support](https://doc.rust-lang.org/rustc/platform-support/android.html): `aarch64-linux-android` target support and Android NDK cross-compilation.

The native daemon is a regular ARM64 Android ELF executable, not an APK or dynamically loaded app library. Android's target-SDK background Activity rules therefore apply to the notification companion, not to the Rust daemon process.
