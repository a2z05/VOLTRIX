plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }
android { namespace = "com.vnerxy.voltrix.popup"; compileSdk = 37; defaultConfig { applicationId = "com.vnerxy.voltrix.popup"; minSdk = 26; targetSdk = 37; versionCode = 20000; versionName = "2.0.0" } }
dependencies { implementation("androidx.core:core-ktx:1.15.0"); implementation("androidx.webkit:webkit:1.12.1") }
