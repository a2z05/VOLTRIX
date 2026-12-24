#!/system/bin/sh
MODDIR=${0%/*}
pkill -f "voltrix daemon"
"$MODDIR/bin/voltrix" reset
pm uninstall com.vnerxy.voltrix >/dev/null 2>&1
rm -rf /data/adb/voltrix
