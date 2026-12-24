#!/bin/sh
set -e
cd "$(dirname "$0")"
J=/usr/lib/android-sdk/platforms/android-23/android.jar
rm -rf out && mkdir -p out/cls
javac -nowarn --release 8 -cp $J -d out/cls app/src/com/vnerxy/voltrix/*.java
dalvik-exchange --dex --min-sdk-version=26 --output=out/classes.dex out/cls
aapt package -f -M app/AndroidManifest.xml -S app/res -I $J -F out/u.apk
(cd out && aapt add u.apk classes.dex >/dev/null)
zipalign -f 4 out/u.apk out/a.apk
[ -f release.jks ] || keytool -genkeypair -keystore release.jks -storepass voltrix123 -keypass voltrix123 -alias v -keyalg RSA -keysize 2048 -validity 10000 -dname CN=a2z >/dev/null 2>&1
apksigner sign --ks release.jks --ks-pass pass:voltrix123 --out out/VOLTRIX.apk out/a.apk
apksigner verify --min-sdk-version 26 out/VOLTRIX.apk && ls -l out/VOLTRIX.apk
