package com.vnerxy.voltrix.popup

import android.Manifest
import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient
import android.content.pm.PackageManager
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.webkit.WebViewAssetLoader
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.util.concurrent.TimeUnit

class MainActivity : Activity() {
  private lateinit var web: WebView
  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    requestNotificationPermission()
    web = WebView(this).apply {
      settings.javaScriptEnabled = true
      settings.domStorageEnabled = false
      settings.allowFileAccess = false
      settings.allowContentAccess = false
      settings.javaScriptCanOpenWindowsAutomatically = false
      webChromeClient = WebChromeClient()
      webViewClient = WebViewClient()
      addJavascriptInterface(NativeBridge(), "VoltrixNative")
    }
    setContentView(web)
    val loader = WebViewAssetLoader.Builder().addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this)).build()
    web.webViewClient = object : WebViewClient() {
      override fun shouldInterceptRequest(view: WebView, request: android.webkit.WebResourceRequest) = loader.shouldInterceptRequest(request.url)
      override fun shouldOverrideUrlLoading(view: WebView, request: android.webkit.WebResourceRequest): Boolean = request.url.host != "appassets.androidplatform.net"
    }
    val route = if (intent.getStringExtra("route") == "popup") "?mode=popup" else ""
    web.loadUrl("https://appassets.androidplatform.net/assets/webui/index.html$route")
  }
  private fun requestNotificationPermission() {
    if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
      ActivityCompat.requestPermissions(this, arrayOf(Manifest.permission.POST_NOTIFICATIONS), 71)
    }
  }
  inner class NativeBridge {
    @JavascriptInterface fun exec(payload: String): String {
      return try {
        val argsJson = JSONArray(payload); val args = mutableListOf<String>()
        for (i in 0 until argsJson.length()) args += argsJson.getString(i)
        val allowed = setOf("status","set-profile","set-slow-duration","set-charge-limit","set-night","set-night-target","set-night-finish","set-popup","diagnose","reconcile")
        require(args.isNotEmpty() && args[0] in allowed) { "Command not allowed" }
        require(args.size <= 2 && args.drop(1).all { it.matches(Regex("[A-Za-z0-9:_-]{1,24}")) }) { "Invalid arguments" }
        val module = "/data/adb/modules/voltrix/bin/voltrixctl"
        val command = (listOf(module) + args).joinToString(" ") { shellQuote(it) }
        val process = ProcessBuilder("su", "-c", command).redirectErrorStream(true).start()
        val output = BufferedReader(InputStreamReader(process.inputStream)).readText()
        val exit = if (process.waitFor(12, TimeUnit.SECONDS)) process.exitValue() else { process.destroyForcibly(); 124 }
        JSONObject().put("exit_code", exit).put("stdout", output).put("stderr", "").toString()
      } catch (e: Exception) { JSONObject().put("exit_code", 1).put("stdout", "").put("stderr", e.message ?: "Unknown error").toString() }
    }
    private fun shellQuote(s: String) = "'" + s.replace("'", "'\\''") + "'"
  }
  override fun onDestroy() { if (::web.isInitialized) web.destroy(); super.onDestroy() }
}
