#!/system/bin/sh
MODDIR=${0%/*}
CTL="$MODDIR/bin/voltrixctl"
PIDFILE=/data/adb/voltrix/voltrixd.pid
if [ -f "$PIDFILE" ]; then
  PID=$(cat "$PIDFILE" 2>/dev/null)
  case "$PID" in ''|*[!0-9]*) ;; *) kill "$PID" 2>/dev/null || true ;; esac
  i=0
  while [ -f "$PIDFILE" ] && [ "$i" -lt 5 ]; do sleep 1; i=$((i+1)); done
fi
# Restore only an override recorded by VOLTRIX and still matching its value.
if [ -x "$CTL" ]; then "$CTL" restore >/dev/null 2>&1 || true; fi
rm -rf /data/adb/voltrix
