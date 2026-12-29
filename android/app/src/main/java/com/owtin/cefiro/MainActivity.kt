package com.owtin.cefiro

import android.annotation.SuppressLint
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.AdapterView
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.Spinner
import androidx.appcompat.app.AppCompatActivity
import java.io.ByteArrayInputStream
import java.net.URLEncoder

class MainActivity : AppCompatActivity() {

    private lateinit var webView: WebView
    private lateinit var urlInput: EditText
    private var shieldLevel = 2 // 0=Off, 1=Suave, 2=Medio, 3=Estricto
    private var searchEngine = "google"

    private val blockedLow = setOf(
        "popads.net", "popcash.net", "propellerads.com", "adcash.com",
        "coinhive.com", "zedo.com", "mgid.com"
    )
    private val blockedMedium = setOf(
        "doubleclick.net", "googlesyndication.com", "googleadservices.com",
        "google-analytics.com", "googletagmanager.com", "adservice.google.com",
        "scorecardresearch.com", "quantserve.com", "taboola.com", "outbrain.com",
        "criteo.com", "adnxs.com", "rubiconproject.com", "pubmatic.com"
    )
    private val blockedStrict = setOf(
        "hotjar.com", "mixpanel.com", "segment.io", "amplitude.com",
        "clarity.ms", "fullstory.com", "sentry.io", "bugsnag.com",
        "connect.facebook.net", "analytics.tiktok.com", "bat.bing.com", "ads-twitter.com"
    )

    private val youtubeAdJs = """
        (() => {
          if (!/(^|\.)youtube\.com$/.test(location.hostname)) return;
          const style = document.createElement('style');
          style.textContent = 'ytd-ad-slot-renderer,ytd-banner-promo-renderer,ytd-promoted-sparkles-web-renderer,ytd-display-ad-renderer,#player-ads,.ytp-ad-overlay-container{display:none!important}';
          if (document.head) document.head.appendChild(style);
          setInterval(() => {
            const p = document.querySelector('.html5-video-player');
            const v = document.querySelector('video');
            if (p && p.classList.contains('ad-showing') && v) {
              v.muted = true;
              if (isFinite(v.duration) && v.duration > 0) v.currentTime = v.duration;
            }
            const skip = document.querySelector('.ytp-ad-skip-button,.ytp-ad-skip-button-modern,.ytp-skip-ad-button');
            if (skip) skip.click();
          }, 500);
        })();
    """.trimIndent()

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#16181d"))
        }

        val bar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.parseColor("#20232a"))
            setPadding(12, 10, 12, 10)
        }

        val btnBack = navButton("←") { if (webView.canGoBack()) webView.goBack() }
        val btnReload = navButton("↻") { webView.reload() }

        urlInput = EditText(this).apply {
            hint = "Buscar o escribir URL..."
            setTextColor(Color.parseColor("#e6e9ef"))
            setHintTextColor(Color.parseColor("#98a0b0"))
            setBackgroundColor(Color.parseColor("#16181d"))
            setPadding(24, 14, 24, 14)
            isSingleLine = true
            imeOptions = EditorInfo.IME_ACTION_GO
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = 8
                marginEnd = 8
            }
            setOnEditorActionListener { _, actionId, event ->
                if (actionId == EditorInfo.IME_ACTION_GO || event?.keyCode == KeyEvent.KEYCODE_ENTER) {
                    navigateTo(text.toString())
                    true
                } else false
            }
        }

        val engineSpinner = Spinner(this).apply {
            val items = listOf("Google", "Duck", "Bing", "Brave")
            adapter = ArrayAdapter(this@MainActivity, android.R.layout.simple_spinner_dropdown_item, items)
            onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                override fun onItemSelected(parent: AdapterView<*>?, view: View?, pos: Int, id: Long) {
                    searchEngine = when (pos) {
                        1 -> "duckduckgo"
                        2 -> "bing"
                        3 -> "brave"
                        else -> "google"
                    }
                }
                override fun onNothingSelected(parent: AdapterView<*>?) {}
            }
        }

        val shieldSpinner = Spinner(this).apply {
            val levels = listOf("Off", "Suave", "Medio", "Estricto")
            adapter = ArrayAdapter(this@MainActivity, android.R.layout.simple_spinner_dropdown_item, levels)
            setSelection(2)
            onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                override fun onItemSelected(parent: AdapterView<*>?, view: View?, pos: Int, id: Long) {
                    shieldLevel = pos
                }
                override fun onNothingSelected(parent: AdapterView<*>?) {}
            }
        }

        bar.addView(btnBack)
        bar.addView(btnReload)
        bar.addView(urlInput)
        bar.addView(engineSpinner)
        bar.addView(shieldSpinner)

        webView = WebView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f
            )
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.databaseEnabled = false
            settings.setSupportMultipleWindows(false)
            webChromeClient = WebChromeClient()
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(
                    view: WebView?,
                    request: WebResourceRequest?
                ): WebResourceResponse? {
                    val host = request?.url?.host?.lowercase() ?: return null
                    if (isBlocked(host)) {
                        return WebResourceResponse("text/plain", "UTF-8", ByteArrayInputStream(ByteArray(0)))
                    }
                    return super.shouldInterceptRequest(view, request)
                }

                override fun onPageFinished(view: WebView?, url: String?) {
                    super.onPageFinished(view, url)
                    if (url != null) urlInput.setText(url)
                    if (shieldLevel >= 2 && url?.contains("youtube.com") == true) {
                        view?.evaluateJavascript(youtubeAdJs, null)
                    }
                }
            }
        }

        root.addView(bar)
        root.addView(webView)
        setContentView(root)

        webView.loadUrl("https://www.google.com/")
    }

    private fun navButton(label: String, action: () -> Unit): Button =
        Button(this).apply {
            text = label
            setTextColor(Color.parseColor("#e6e9ef"))
            setBackgroundColor(Color.TRANSPARENT)
            minimumWidth = 0
            minWidth = 0
            setPadding(16, 8, 16, 8)
            setOnClickListener { action() }
        }

    private fun hostMatches(host: String, list: Set<String>): Boolean =
        list.any { host == it || host.endsWith(".$it") }

    private fun isBlocked(host: String): Boolean {
        if (shieldLevel == 0) return false
        if (shieldLevel >= 1 && hostMatches(host, blockedLow)) return true
        if (shieldLevel >= 2 && hostMatches(host, blockedMedium)) return true
        if (shieldLevel >= 3 && hostMatches(host, blockedStrict)) return true
        return false
    }

    private fun navigateTo(raw: String) {
        val input = raw.trim()
        val url = when {
            input.startsWith("http://") || input.startsWith("https://") -> input
            !input.contains(' ') && input.contains('.') -> "https://$input"
            else -> {
                val q = URLEncoder.encode(input, "UTF-8")
                when (searchEngine) {
                    "duckduckgo" -> "https://duckduckgo.com/?q=$q"
                    "bing" -> "https://www.bing.com/search?q=$q"
                    "brave" -> "https://search.brave.com/search?q=$q"
                    else -> "https://www.google.com/search?q=$q"
                }
            }
        }
        webView.loadUrl(url)
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (webView.canGoBack()) webView.goBack()
        else super.onBackPressed()
    }
}
