#!/system/bin/sh
[ "$ARCH" = arm64 ] || abort "VOLTRIX needs an arm64 device"
set_perm "$MODPATH/bin/voltrix" 0 0 0755
set_perm "$MODPATH/service.sh" 0 0 0755
set_perm "$MODPATH/uninstall.sh" 0 0 0755
ui_print "- Installing the app"
# pm cannot read the module folder on some ROMs, so go through /data/local/tmp
cp "$MODPATH/app/VOLTRIX.apk" /data/local/tmp/voltrix.apk
# Skip the Play Protect check for this root install, then put the setting back
ui_print "- Pausing install verification for this install only"
OLD=$(settings get global verifier_verify_adb_installs)
settings put global verifier_verify_adb_installs 0
if ! pm install -r /data/local/tmp/voltrix.apk >/dev/null 2>&1; then
    # 2.x was signed with a different key, so it has to be removed first
    pm uninstall com.vnerxy.voltrix >/dev/null 2>&1
    pm install /data/local/tmp/voltrix.apk >/dev/null 2>&1 || ui_print "! Install app/VOLTRIX.apk by hand"
fi
if [ "$OLD" = null ]; then
    settings delete global verifier_verify_adb_installs >/dev/null
else
    settings put global verifier_verify_adb_installs "$OLD"
fi
rm -f /data/local/tmp/voltrix.apk
appops set com.vnerxy.voltrix SYSTEM_ALERT_WINDOW allow >/dev/null 2>&1
ui_print "- Reboot, then grant VOLTRIX root in your root manager"
