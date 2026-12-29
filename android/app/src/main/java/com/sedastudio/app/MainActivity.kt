package com.sedastudio.app

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

class MainActivity : AppCompatActivity() {

    private val serverPort = 8765
    private val assetStamp = "v1-rust-tinyasr"

    private lateinit var webView: WebView
    private lateinit var splashOverlay: LinearLayout
    private lateinit var statusText: TextView

    private var pendingWebPermission: PermissionRequest? = null
    private var fileChooserCallback: ValueCallback<Array<Uri>>? = null

    private val micPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        val req = pendingWebPermission
        pendingWebPermission = null
        if (req != null) {
            if (granted) {
                req.grant(req.resources)
            } else {
                req.deny()
            }
        }
    }

    private val filePickerLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val cb = fileChooserCallback
        fileChooserCallback = null
        if (cb == null) return@registerForActivityResult
        val uris = if (result.resultCode == RESULT_OK) {
            val data = result.data
            when {
                data?.data != null -> arrayOf(data.data!!)
                data?.clipData != null -> Array(data.clipData!!.itemCount) { i ->
                    data.clipData!!.getItemAt(i).uri
                }
                else -> emptyArray()
            }
        } else {
            emptyArray()
        }
        cb.onReceiveValue(uris)
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.statusBarColor = Color.parseColor("#090B11")
        window.navigationBarColor = Color.parseColor("#090B11")
        WindowCompat.getInsetsController(window, window.decorView).apply {
            isAppearanceLightStatusBars = false
            isAppearanceLightNavigationBars = false
        }

        val root = FrameLayout(this).apply {
            setBackgroundColor(Color.parseColor("#090B11"))
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        }

        webView = WebView(this).apply {
            setBackgroundColor(Color.parseColor("#090B11"))
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT,
            )
            visibility = View.INVISIBLE
            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                databaseEnabled = true
                allowFileAccess = true
                mediaPlaybackRequiresUserGesture = false
                mixedContentMode = WebSettings.MIXED_CONTENT_ALWAYS_ALLOW
                cacheMode = WebSettings.LOAD_DEFAULT
            }
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView?,
                    request: WebResourceRequest?,
                ): Boolean {
                    val uri = request?.url ?: return false
                    return if (uri.host == "127.0.0.1" || uri.host == "localhost") {
                        false
                    } else {
                        try {
                            startActivity(Intent(Intent.ACTION_VIEW, uri))
                        } catch (_: Exception) {
                        }
                        true
                    }
                }
            }
            webChromeClient = object : WebChromeClient() {
                override fun onPermissionRequest(request: PermissionRequest) {
                    runOnUiThread {
                        val wantsAudio = request.resources.contains(PermissionRequest.RESOURCE_AUDIO_CAPTURE)
                        if (!wantsAudio) {
                            request.grant(request.resources)
                            return@runOnUiThread
                        }
                        val hasMic = ContextCompat.checkSelfPermission(
                            this@MainActivity,
                            Manifest.permission.RECORD_AUDIO,
                        ) == PackageManager.PERMISSION_GRANTED
                        if (hasMic) {
                            request.grant(request.resources)
                        } else {
                            pendingWebPermission = request
                            micPermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
                        }
                    }
                }

                override fun onShowFileChooser(
                    webView: WebView?,
                    filePathCallback: ValueCallback<Array<Uri>>,
                    fileChooserParams: FileChooserParams,
                ): Boolean {
                    fileChooserCallback?.onReceiveValue(null)
                    fileChooserCallback = filePathCallback
                    val intent = Intent(Intent.ACTION_GET_CONTENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "audio/*"
                        putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("audio/*", "video/*"))
                    }
                    return try {
                        filePickerLauncher.launch(Intent.createChooser(intent, "انتخاب فایل صوتی"))
                        true
                    } catch (_: Exception) {
                        fileChooserCallback = null
                        false
                    }
                }
            }
        }

        splashOverlay = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setBackgroundColor(Color.parseColor("#090B11"))
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT,
            )
            val title = TextView(this@MainActivity).apply {
                text = "صدا استودیو"
                setTextColor(Color.parseColor("#F8FAFC"))
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 26f)
                paint.isFakeBoldText = true
                gravity = Gravity.CENTER
            }
            val spinner = ProgressBar(this@MainActivity).apply {
                isIndeterminate = true
                val lp = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                )
                lp.topMargin = 48
                layoutParams = lp
            }
            statusText = TextView(this@MainActivity).apply {
                text = "در حال آماده‌سازی صدا استودیو..."
                setTextColor(Color.parseColor("#94A3B8"))
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
                gravity = Gravity.CENTER
                val lp = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                )
                lp.topMargin = 32
                layoutParams = lp
            }
            addView(title)
            addView(spinner)
            addView(statusText)
        }

        root.addView(webView)
        root.addView(splashOverlay)
        setContentView(root)

        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime())
            v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            insets
        }

        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    if (webView.canGoBack()) {
                        webView.goBack()
                    } else {
                        isEnabled = false
                        onBackPressedDispatcher.onBackPressed()
                    }
                }
            },
        )

        bootEmbeddedEngine()
    }

    private fun bootEmbeddedEngine() {
        thread(name = "seda-boot") {
            try {
                val baseDir = filesDir
                val webDir = File(baseDir, "web")
                val modelsDir = File(baseDir, "models")
                val dataDir = File(baseDir, "data")
                val demoFile = File(baseDir, "demo_meeting.wav")
                val stampFile = File(baseDir, ".asset_stamp")

                val currentStamp = if (stampFile.exists()) stampFile.readText().trim() else ""
                if (currentStamp != assetStamp || !File(modelsDir, "en-fa.tzf").exists() || !File(webDir, "index.html").exists()) {
                    runOnUiThread { statusText.text = "در حال استخراج موتور و مدل‌های هوشمند..." }
                    copyAssetDir("web", webDir)
                    copyAssetDir("models", modelsDir)
                    copySingleAsset("demo_meeting.wav", demoFile)
                    stampFile.writeText(assetStamp)
                }

                dataDir.mkdirs()
                runOnUiThread { statusText.text = "در حال راه‌اندازی موتور راست..." }
                val rc = SedaNative.startServer(
                    serverPort,
                    dataDir.absolutePath,
                    webDir.absolutePath,
                    modelsDir.absolutePath,
                    if (demoFile.exists()) demoFile.absolutePath else "",
                )
                if (rc != 0) {
                    throw RuntimeException("Native server failed with code $rc")
                }

                waitForHealth("http://127.0.0.1:$serverPort/api/health")

                runOnUiThread {
                    webView.loadUrl("http://127.0.0.1:$serverPort/")
                    webView.visibility = View.VISIBLE
                    splashOverlay.animate().alpha(0f).setDuration(260).withEndAction {
                        splashOverlay.visibility = View.GONE
                    }.start()
                }
            } catch (e: Exception) {
                runOnUiThread {
                    statusText.text = "خطا در راه‌اندازی: ${e.message}"
                }
            }
        }
    }

    private fun copyAssetDir(assetPath: String, destDir: File) {
        val entries = assets.list(assetPath) ?: return
        if (entries.isEmpty()) {
            copySingleAsset(assetPath, destDir)
            return
        }
        destDir.mkdirs()
        for (name in entries) {
            val childAsset = if (assetPath.isEmpty()) name else "$assetPath/$name"
            val childDest = File(destDir, name)
            val subEntries = assets.list(childAsset)
            if (subEntries != null && subEntries.isNotEmpty()) {
                copyAssetDir(childAsset, childDest)
            } else {
                copySingleAsset(childAsset, childDest)
            }
        }
    }

    private fun copySingleAsset(assetPath: String, destFile: File) {
        destFile.parentFile?.mkdirs()
        assets.open(assetPath).use { input ->
            FileOutputStream(destFile).use { output ->
                input.copyTo(output, bufferSize = 64 * 1024)
            }
        }
    }

    private fun waitForHealth(urlStr: String) {
        val start = System.currentTimeMillis()
        while (System.currentTimeMillis() - start < 20_000L) {
            try {
                val conn = URL(urlStr).openConnection() as HttpURLConnection
                conn.connectTimeout = 500
                conn.readTimeout = 500
                val code = conn.responseCode
                conn.disconnect()
                if (code == 200) return
            } catch (_: Exception) {
            }
            Thread.sleep(150)
        }
    }

    override fun onDestroy() {
        webView.destroy()
        super.onDestroy()
    }
}
