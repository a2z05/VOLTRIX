#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
[[ -x module/bin/voltrixd && -x module/bin/voltrixctl ]] || { echo "Build Rust binaries first: scripts/build-rust.sh" >&2; exit 1; }
[[ -f popup-app/app/build/outputs/apk/debug/app-debug.apk ]] || { echo "Build popup APK first: gradle -p popup-app :app:assembleDebug" >&2; exit 1; }
mkdir -p module/popup
cp popup-app/app/build/outputs/apk/debug/app-debug.apk module/popup/popup-app.apk
OUT="$ROOT/VOLTRIX-2.0.0-rust.zip"
rm -f "$OUT"
(cd module && zip -qr "$OUT" .)
echo "Created $OUT"
