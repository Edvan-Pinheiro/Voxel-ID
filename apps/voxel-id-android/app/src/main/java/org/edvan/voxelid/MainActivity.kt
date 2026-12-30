package org.edvan.voxelid

import android.annotation.SuppressLint
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
import android.util.Base64
import android.util.Log
import android.view.View
import android.view.WindowManager
import android.webkit.ConsoleMessage
import android.webkit.JavascriptInterface
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.Toast
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import java.io.ByteArrayInputStream
import java.io.IOException

/**
 * Voxel-ID Android Tablet host activity.
 *
 * Serves the Rust + WebAssembly + WebGL2 studio 100% offline from bundled APK assets with
 * exact MIME types (including application/wasm), hardware-accelerated canvas rendering,
 * touch and stylus input, and native Storage Access Framework (SAF) import/export.
 */
class MainActivity : AppCompatActivity() {

    companion object {
        private const val TAG = "VoxelID"
        private const val APP_HOST = "appassets.androidplatform.net"
        private const val APP_ENTRY_URL = "https://$APP_HOST/index.html"
    }

    private lateinit var webView: WebView
    private var fileChooserCallback: ValueCallback<Array<Uri>>? = null
    private var pendingSaveBytes: ByteArray? = null
    private var pendingSaveName: String = "voxel-id-export.bin"
    private var lastBackPressMs: Long = 0L

    private val openDocumentLauncher =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
            val callback = fileChooserCallback
            fileChooserCallback = null
            if (callback != null) {
                callback.onReceiveValue(if (uri != null) arrayOf(uri) else null)
            }
        }

    private val createDocumentLauncher =
        registerForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri: Uri? ->
            val bytes = pendingSaveBytes
            val fileName = pendingSaveName
            pendingSaveBytes = null
            if (uri == null || bytes == null) {
                return@registerForActivityResult
            }
            try {
                contentResolver.openOutputStream(uri)?.use { out ->
                    out.write(bytes)
                    out.flush()
                }
                Toast.makeText(
                    this,
                    getString(R.string.file_saved, fileName),
                    Toast.LENGTH_SHORT
                ).show()
            } catch (e: Exception) {
                Log.e(TAG, "Failed to save file $fileName", e)
                Toast.makeText(
                    this,
                    getString(R.string.file_save_error, e.message ?: "IO"),
                    Toast.LENGTH_LONG
                ).show()
            }
        }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        applyImmersiveMode()

        val root = FrameLayout(this).apply {
            setBackgroundColor(Color.parseColor("#1D1F24"))
        }

        webView = WebView(this).apply {
            setBackgroundColor(Color.parseColor("#1D1F24"))
            overScrollMode = View.OVER_SCROLL_NEVER
            isVerticalScrollBarEnabled = false
            isHorizontalScrollBarEnabled = false
            setLayerType(View.LAYER_TYPE_HARDWARE, null)

            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                databaseEnabled = true
                useWideViewPort = true
                loadWithOverviewMode = true
                setSupportZoom(false)
                builtInZoomControls = false
                displayZoomControls = false
                allowFileAccess = false
                allowContentAccess = true
                mediaPlaybackRequiresUserGesture = false
                cacheMode = WebSettings.LOAD_NO_CACHE
            }

            addJavascriptInterface(AndroidFileBridge(), "VoxelAndroid")

            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(
                    view: WebView,
                    request: WebResourceRequest
                ): WebResourceResponse? {
                    val uri = request.url
                    if (uri.host != APP_HOST) {
                        // 100% offline: block any external network requests cleanly.
                        return WebResourceResponse(
                            "text/plain",
                            "utf-8",
                            403,
                            "Offline",
                            emptyMap(),
                            ByteArrayInputStream(ByteArray(0))
                        )
                    }
                    return serveBundledAsset(uri.path ?: "/index.html")
                }

                override fun shouldOverrideUrlLoading(
                    view: WebView,
                    request: WebResourceRequest
                ): Boolean {
                    return request.url.host != APP_HOST
                }
            }

            webChromeClient = object : WebChromeClient() {
                override fun onConsoleMessage(consoleMessage: ConsoleMessage): Boolean {
                    val msg = "[WebView:${consoleMessage.messageLevel()}] " +
                        "${consoleMessage.message()} (${consoleMessage.sourceId()}:${consoleMessage.lineNumber()})"
                    if (consoleMessage.messageLevel() == ConsoleMessage.MessageLevel.ERROR) {
                        Log.e(TAG, msg)
                    } else {
                        Log.i(TAG, msg)
                    }
                    return true
                }

                override fun onShowFileChooser(
                    webView: WebView,
                    filePathCallback: ValueCallback<Array<Uri>>,
                    fileChooserParams: FileChooserParams
                ): Boolean {
                    fileChooserCallback?.onReceiveValue(null)
                    fileChooserCallback = filePathCallback
                    return try {
                        openDocumentLauncher.launch(arrayOf("*/*"))
                        true
                    } catch (e: Exception) {
                        Log.e(TAG, "Unable to open SAF picker", e)
                        fileChooserCallback = null
                        false
                    }
                }
            }
        }

        root.addView(
            webView,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT
            )
        )
        setContentView(root)

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val now = SystemClock.elapsedRealtime()
                if (now - lastBackPressMs < 2000L) {
                    finish()
                } else {
                    lastBackPressMs = now
                    Toast.makeText(
                        this@MainActivity,
                        getString(R.string.back_exit_hint),
                        Toast.LENGTH_SHORT
                    ).show()
                }
            }
        })

        webView.loadUrl(APP_ENTRY_URL)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            applyImmersiveMode()
        }
    }

    override fun onPause() {
        webView.onPause()
        super.onPause()
    }

    override fun onResume() {
        super.onResume()
        webView.onResume()
        applyImmersiveMode()
    }

    override fun onDestroy() {
        webView.destroy()
        super.onDestroy()
    }

    private fun applyImmersiveMode() {
        val controller = WindowInsetsControllerCompat(window, window.decorView)
        controller.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        controller.hide(WindowInsetsCompat.Type.systemBars())
    }

    private fun serveBundledAsset(rawPath: String): WebResourceResponse {
        val cleanPath = rawPath
            .substringBefore('?')
            .substringBefore('#')
            .trimStart('/')
            .ifEmpty { "index.html" }

        if (cleanPath.contains("..")) {
            return notFoundResponse()
        }

        return try {
            val stream = assets.open("web/$cleanPath")
            val (mime, encoding) = mimeForPath(cleanPath)
            val headers = mapOf(
                "Cache-Control" to "no-store",
                "Cross-Origin-Resource-Policy" to "same-origin"
            )
            WebResourceResponse(mime, encoding, 200, "OK", headers, stream)
        } catch (e: IOException) {
            Log.w(TAG, "Asset not found: web/$cleanPath")
            notFoundResponse()
        }
    }

    private fun notFoundResponse(): WebResourceResponse =
        WebResourceResponse(
            "text/plain",
            "utf-8",
            404,
            "Not Found",
            emptyMap(),
            ByteArrayInputStream(ByteArray(0))
        )

    private fun mimeForPath(path: String): Pair<String, String?> = when {
        path.endsWith(".wasm", ignoreCase = true) -> "application/wasm" to null
        path.endsWith(".js", ignoreCase = true) -> "application/javascript" to "utf-8"
        path.endsWith(".mjs", ignoreCase = true) -> "application/javascript" to "utf-8"
        path.endsWith(".html", ignoreCase = true) -> "text/html" to "utf-8"
        path.endsWith(".css", ignoreCase = true) -> "text/css" to "utf-8"
        path.endsWith(".json", ignoreCase = true) -> "application/json" to "utf-8"
        path.endsWith(".png", ignoreCase = true) -> "image/png" to null
        path.endsWith(".svg", ignoreCase = true) -> "image/svg+xml" to "utf-8"
        path.endsWith(".ico", ignoreCase = true) -> "image/x-icon" to null
        else -> "application/octet-stream" to null
    }

    private inner class AndroidFileBridge {
        @JavascriptInterface
        fun saveFile(filename: String, mime: String, base64Data: String) {
            val safeName = filename.ifBlank { "voxel-id-export.bin" }
            val decoded = try {
                Base64.decode(base64Data, Base64.DEFAULT)
            } catch (e: IllegalArgumentException) {
                Log.e(TAG, "Invalid base64 payload for $safeName", e)
                return
            }
            runOnUiThread {
                pendingSaveName = safeName
                pendingSaveBytes = decoded
                try {
                    createDocumentLauncher.launch(safeName)
                } catch (e: Exception) {
                    Log.e(TAG, "Unable to open SAF create document dialog", e)
                    Toast.makeText(
                        this@MainActivity,
                        getString(R.string.file_save_error, e.message ?: "SAF"),
                        Toast.LENGTH_LONG
                    ).show()
                }
            }
        }
    }
}
