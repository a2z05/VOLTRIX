# Popup companion

The APK is not the engine and does not run a background polling service. The Rust daemon sends one explicit broadcast when power-supply state changes. The receiver posts a high-importance notification with 67W, Normal and Slow actions. Each action invokes the allowlisted `voltrixctl set-profile <profile>` command through `su`. Tapping the notification opens the shared WebView page in compact chooser mode. The same HTML/CSS/JS bundle is used by KernelSU's module WebUI and by the companion APK; only the privileged command bridge differs.

On Android 13+, the user must open the companion once and grant notification permission. Android 17 background-launch policy means the app must not try to force an Activity onscreen just because a cable was attached. Notification actions are the supported user-mediated entry point.
