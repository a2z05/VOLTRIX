<p align="center"><img src="docs/banner.svg" alt="VOLTRIX" width="100%"></p>

<p align="center">Charging control for rooted Android, with a Rust core. tested on the Poco X6.</p>

<p align="center">
<img src="docs/app.svg" alt="App screen" width="45%">
<img src="docs/popup.svg" alt="Plug-in card" width="45%">
</p>
<p align="center"><sub>Illustrations with sample values, not device screenshots.</sub></p>

## Features

- Set any wattage from 5 to 240 W for Fast, Normal and Slow. It is a ceiling: phone and charger set the real maximum.
- Charge limit with 5% hysteresis.
- Thermal gate that restores protection at your chosen temperature (48 °C at most).
- Overnight charging with its own start time, ready-by time and target. The card offers it only during those hours, and it can start by itself. It uses the Slow wattage, then your selected speed in the last hour. After the ready-by time your normal limit applies again.
- Small plug-in card, top or bottom, with adjustable duration.
- No wakelock on battery. On battery the daemon has no timer: it sleeps until the kernel reports a power change.

## Install

1. Download the module zip from Releases.
2. Flash it in Magisk, KernelSU or APatch, then reboot.
3. Open VOLTRIX and allow root. In KernelSU and APatch, enable it in the manager.

The installer pauses the verifier for adb installs while it installs the app, then restores your setting.

## Build

Run `sh build.sh` for the APK (needs the Android SDK tools and your own `release.jks`, created if missing). Build the core with:

```sh
cd rust && RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target aarch64-unknown-linux-gnu
```

## Warning

Early release, not yet verified on other devices. Lifting thermal throttling adds heat and battery wear. Use at your own risk.
