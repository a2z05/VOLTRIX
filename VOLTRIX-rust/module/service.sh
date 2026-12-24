#!/system/bin/sh
MODDIR=${0%/*}
DATA=/data/adb/voltrix
mkdir -p "$DATA"
chmod 0700 "$DATA"
export PATH=/system/bin:/system/xbin:/vendor/bin
export VOLTRIX_MODULE_DIR="$MODDIR"
if [ ! -x "$MODDIR/bin/voltrixd" ] || [ ! -x "$MODDIR/bin/voltrixctl" ]; then
  echo "VOLTRIX: missing ARM64 Rust binaries" >> "$DATA/daemon.log"
  exit 1
fi
# Wait for Android's power-supply class to appear; no periodic watcher is started.
i=0
while [ ! -d /sys/class/power_supply ] && [ "$i" -lt 30 ]; do sleep 1; i=$((i+1)); done
if [ -f "$DATA/voltrixd.pid" ]; then
  PID=$(cat "$DATA/voltrixd.pid" 2>/dev/null)
  case "$PID" in
    ''|*[!0-9]*) ;;
    *) if [ -r "/proc/$PID/cmdline" ] && tr '\000' ' ' < "/proc/$PID/cmdline" | grep -q 'voltrixd'; then exit 0; fi ;;
  esac
fi
nohup "$MODDIR/bin/voltrixd" >> "$DATA/daemon.log" 2>&1 &
