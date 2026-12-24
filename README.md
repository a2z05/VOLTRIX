# VOLTRIX 3.0.0 source

rust/ is the core, app/ is the Android UI (Java), module/ is the boot and install glue.
build.sh builds the APK. Build the core with: cargo build --release --target aarch64-unknown-linux-gnu (crt-static).
release.jks signs the app (password voltrix123); keep it private, updates need it.
