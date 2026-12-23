#!/system/bin/sh
MODDIR=${0%/*}
PKG=com.vnerxy.voltrix.popup
if ! pm path "$PKG" >/dev/null 2>&1; then
  APK="$MODDIR/popup/popup-app.apk"
  if [ -f "$APK" ]; then
    pm install -r "$APK" || { echo "VOLTRIX: failed to install popup companion."; exit 1; }
  else
    echo "VOLTRIX popup APK missing. Install popup-app-release.apk from the build artifacts."
    exit 1
  fi
fi
am start --user 0 -n "$PKG/.MainActivity" --es route settings
