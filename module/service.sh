#!/system/bin/sh
# Boot glue only; all logic is in the Rust binary.
MODDIR=${0%/*}
until [ "$(getprop sys.boot_completed)" = 1 ]; do sleep 3; done
mkdir -p /data/adb/voltrix
while [ -d "$MODDIR" ] && [ ! -f "$MODDIR/disable" ] && [ ! -f "$MODDIR/remove" ]; do
    "$MODDIR/bin/voltrix" daemon >/dev/null 2>&1
    "$MODDIR/bin/voltrix" reset
    sleep 5
done &
