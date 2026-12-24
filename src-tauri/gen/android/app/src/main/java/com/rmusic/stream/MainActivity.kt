package com.rmusic.stream

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.view.View
import android.view.KeyEvent
import android.view.WindowManager
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient
import android.webkit.WebSettings
import android.webkit.CookieManager
import android.provider.Settings
import android.net.Uri
import android.app.Dialog
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Button
import android.graphics.Color
import android.graphics.Typeface
import android.Manifest
import android.content.pm.PackageManager
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import org.json.JSONObject
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.UserAgentMetadata
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

class MainActivity : TauriActivity() {
    private var wakeLock: PowerManager.WakeLock? = null
    private var mediaSession: MediaSession? = null
    private var notificationManager: NotificationManager? = null
    private var targetWebView: WebView? = null
    private var noisyReceiver: BroadcastReceiver? = null
    private var isNoisyReceiverRegistered: Boolean = false

    private var mediaButtonClicks: Int = 0
    private val mediaButtonHandler = Handler(Looper.getMainLooper())
    private val mediaButtonRunnable = Runnable {
        if (mediaButtonClicks == 1) {
            if (isPlayingState) {
                dispatchToJs("pause")
            } else {
                dispatchToJs("play")
            }
        }
        mediaButtonClicks = 0
    }

    private var lastTitle: String = "RMusic"
    private var lastArtist: String = "Not Playing"
    private var lastAlbum: String = "RMusic"
    private var lastDurationSecs: Long = 0
    private var lastPositionSecs: Long = 0
    private var isPlayingState: Boolean = false
    private var lastArtworkUrl: String? = null
    private var currentArtworkBitmap: Bitmap? = null

    private var audioManager: AudioManager? = null
    private var audioFocusRequest: AudioFocusRequest? = null
    private var hasAudioFocus: Boolean = false
    private var resumeOnFocusGain: Boolean = false

    @Volatile
    private var safeTopDp: Int = 0
    @Volatile
    private var safeBottomDp: Int = 0

    fun getSafeTopDp(): Int = safeTopDp
    fun getSafeBottomDp(): Int = safeBottomDp

    private fun pushSafeAreaToWebView() {
        val wv = targetWebView ?: return
        val top = safeTopDp
        val bottom = safeBottomDp
        wv.post {
            try {
                wv.evaluateJavascript(
                    "document.documentElement.style.setProperty('--safe-top','${top}px');document.documentElement.style.setProperty('--safe-bottom','${bottom}px');",
                    null
                )
            } catch (_: Exception) {}
        }
    }

    private val requestAudioPermLauncher =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            targetWebView?.evaluateJavascript(
                "window.__onAndroidAudioPermissionResult && window.__onAndroidAudioPermissionResult(${if (granted) "true" else "false"})",
                null
            )
        }

    private val pickFolderLauncher =
        registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
            var resolvedPath: String? = null
            if (uri != null) {
                try {
                    contentResolver.takePersistableUriPermission(
                        uri,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION
                    )
                } catch (_: Exception) {}
                resolvedPath = resolveTreeUriToPath(uri)
            }
            val jsArg = if (resolvedPath != null) JSONObject.quote(resolvedPath) else "null"
            targetWebView?.evaluateJavascript(
                "window.__onAndroidFolderPicked && window.__onAndroidFolderPicked($jsArg)",
                null
            )
        }

    fun audioStoragePermissionName(): String {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_AUDIO
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }
    }

    fun hasAudioStoragePermission(): Boolean {
        return ContextCompat.checkSelfPermission(this, audioStoragePermissionName()) == PackageManager.PERMISSION_GRANTED
    }

    fun requestAudioPermissionFromJs() {
        if (hasAudioStoragePermission()) {
            targetWebView?.evaluateJavascript(
                "window.__onAndroidAudioPermissionResult && window.__onAndroidAudioPermissionResult(true)",
                null
            )
            return
        }
        requestAudioPermLauncher.launch(audioStoragePermissionName())
    }

    fun launchFolderPicker() {
        pickFolderLauncher.launch(null)
    }

    private fun resolveTreeUriToPath(uri: Uri): String? {
        try {
            val docId = DocumentsContract.getTreeDocumentId(uri) ?: return null
            val authority = uri.authority ?: ""
            if (authority == "com.android.providers.downloads.documents") {
                if (docId.startsWith("raw:")) {
                    return docId.removePrefix("raw:")
                }
                return Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).absolutePath
            }
            val parts = docId.split(":", limit = 2)
            val vol = parts.getOrNull(0) ?: return null
            val rel = parts.getOrElse(1) { "" }.trimStart('/')
            val base = when (vol) {
                "primary" -> Environment.getExternalStorageDirectory().absolutePath
                "home" -> Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS).absolutePath
                else -> "/storage/$vol"
            }
            val candidate = if (rel.isNotEmpty()) "$base/$rel" else base
            if (java.io.File(candidate).exists()) return candidate
            return candidate
        } catch (_: Exception) {
            return null
        }
    }

    private val audioFocusChangeListener = AudioManager.OnAudioFocusChangeListener { focusChange ->
        when (focusChange) {
            AudioManager.AUDIOFOCUS_LOSS -> {
                hasAudioFocus = false
                resumeOnFocusGain = false
                dispatchToJs("pause")
            }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                resumeOnFocusGain = isPlayingState
                dispatchToJs("pause")
            }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                // Keep playing through notification sounds
            }
            AudioManager.AUDIOFOCUS_GAIN -> {
                hasAudioFocus = true
                if (resumeOnFocusGain) {
                    resumeOnFocusGain = false
                    dispatchToJs("play")
                }
            }
        }
    }

    fun requestAudioFocus(): Boolean {
        try {
            if (audioManager == null) {
                audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager
            }
            val res = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                if (audioFocusRequest == null) {
                    val playbackAttributes = AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build()
                    audioFocusRequest = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                        .setAudioAttributes(playbackAttributes)
                        .setAcceptsDelayedFocusGain(true)
                        .setOnAudioFocusChangeListener(audioFocusChangeListener)
                        .build()
                }
                audioManager?.requestAudioFocus(audioFocusRequest!!) ?: AudioManager.AUDIOFOCUS_REQUEST_FAILED
            } else {
                @Suppress("DEPRECATION")
                audioManager?.requestAudioFocus(
                    audioFocusChangeListener,
                    AudioManager.STREAM_MUSIC,
                    AudioManager.AUDIOFOCUS_GAIN
                ) ?: AudioManager.AUDIOFOCUS_REQUEST_FAILED
            }
            hasAudioFocus = (res == AudioManager.AUDIOFOCUS_REQUEST_GRANTED)
            return hasAudioFocus
        } catch (_: Exception) {
            return false
        }
    }

    fun abandonAudioFocus() {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                audioFocusRequest?.let { audioManager?.abandonAudioFocusRequest(it) }
            } else {
                @Suppress("DEPRECATION")
                audioManager?.abandonAudioFocus(audioFocusChangeListener)
            }
        } catch (_: Exception) {}
        hasAudioFocus = false
        resumeOnFocusGain = false
    }

    override val handleBackNavigation: Boolean = false

    companion object {
        const val CHANNEL_ID = "rmusic_playback_channel"
        const val NOTIFICATION_ID = 1001
        const val ACTION_PLAY = "com.rmusic.stream.ACTION_PLAY"
        const val ACTION_PAUSE = "com.rmusic.stream.ACTION_PAUSE"
        const val ACTION_NEXT = "com.rmusic.stream.ACTION_NEXT"
        const val ACTION_PREV = "com.rmusic.stream.ACTION_PREV"
        const val ACTION_LIKE = "com.rmusic.stream.ACTION_LIKE"
        var instance: MainActivity? = null
    }

    private val mediaActionReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            when (intent?.action) {
                ACTION_PLAY -> dispatchToJs("play")
                ACTION_PAUSE -> dispatchToJs("pause")
                ACTION_NEXT -> dispatchToJs("next")
                ACTION_PREV -> dispatchToJs("previous")
                ACTION_LIKE -> {
                    RMusicAppWidgetProvider.isLiked = !RMusicAppWidgetProvider.isLiked
                    RMusicAppWidgetProvider.updateAllWidgets(this@MainActivity)
                    dispatchToJs("like")
                }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        instance = this
        try {
            android.system.Os.setenv("RMUSIC_INTERNAL_DATA_DIR", filesDir.absolutePath, true)
        } catch (_: Exception) {}
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        WindowCompat.getInsetsController(window, window.decorView)?.apply {
            isAppearanceLightStatusBars = false
            isAppearanceLightNavigationBars = false
        }

        // Track Android status bar / cutout & nav bar insets in CSS dp for reliable WebView safe-area spacing
        ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { _, insets ->
            val topPx = insets.getInsets(
                WindowInsetsCompat.Type.statusBars() or WindowInsetsCompat.Type.displayCutout()
            ).top
            val bottomPx = insets.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom
            val density = resources.displayMetrics.density.coerceAtLeast(1f)
            safeTopDp = kotlin.math.ceil((topPx / density).toDouble()).toInt()
            safeBottomDp = kotlin.math.ceil((bottomPx / density).toDouble()).toInt()
            pushSafeAreaToWebView()
            insets
        }
        ViewCompat.requestApplyInsets(window.decorView)

        // Window Hardware Acceleration for buttery 60-120fps
        window.setFlags(
            WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
            WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED
        )

        // 1. Setup Partial WakeLock instance for playback
        try {
            val powerManager = getSystemService(POWER_SERVICE) as PowerManager
            wakeLock = powerManager.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "RMusic:AudioWakeLock")
        } catch (_: Exception) {}

        // 2. Hardware / Gesture Back Button Interceptor
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val wv = targetWebView
                if (wv != null) {
                    wv.evaluateJavascript("window.__onAndroidBackPressed ? window.__onAndroidBackPressed() : false") { result ->
                        val handled = result != null && (result == "true" || result == "\"true\"")
                        if (!handled) {
                            moveTaskToBack(true)
                        }
                    }
                } else {
                    moveTaskToBack(true)
                }
            }
        })

        // 3. Setup Android MediaSession for Lockscreen & Bluetooth headset controls
        setupMediaSession()

        // 4. Setup Notification Channel (Android 8.0+)
        setupNotificationChannel()

        // 5. Register ACTION_AUDIO_BECOMING_NOISY to auto-pause on headphone unplug
        setupAudioBecomingNoisy()

        // 6. Register Media Action Receiver
        val filter = IntentFilter().apply {
            addAction(ACTION_PLAY)
            addAction(ACTION_PAUSE)
            addAction(ACTION_NEXT)
            addAction(ACTION_PREV)
            addAction(ACTION_LIKE)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(mediaActionReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(mediaActionReceiver, filter)
        }

        // 7. Prepare writable music storage on all volumes (Internal & SD Card)
        discoverAndPrepareStorageDirs()
    }

    fun discoverAndPrepareStorageDirs(): List<String> {
        val dirs = linkedSetOf<String>()
        try {
            @Suppress("DEPRECATION")
            getExternalMediaDirs()?.forEach { base ->
                if (base != null) {
                    val mediaDir = java.io.File(base, "RMusic")
                    mediaDir.mkdirs()
                    if (mediaDir.exists() && mediaDir.canWrite()) {
                        dirs.add(mediaDir.absolutePath)
                    }
                }
            }
            getExternalFilesDirs(android.os.Environment.DIRECTORY_MUSIC)?.forEach { dir ->
                if (dir != null) {
                    dir.mkdirs()
                    if (dir.exists() && dir.canWrite()) {
                        dirs.add(dir.absolutePath)
                    }
                }
            }
            if (dirs.isNotEmpty()) {
                android.system.Os.setenv("RMUSIC_STORAGE_DIRS", dirs.joinToString("|"), true)
            }
        } catch (_: Exception) {}
        return dirs.toList()
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        targetWebView = webView
        webView.addJavascriptInterface(AndroidMediaBridge(this), "AndroidMediaBridge")

        // Prevent white flash and keep GPU compositing smooth on dark surface
        webView.setBackgroundColor(Color.parseColor("#050507"))
        webView.setLayerType(View.LAYER_TYPE_HARDWARE, null)
        webView.overScrollMode = View.OVER_SCROLL_NEVER
        webView.isVerticalScrollBarEnabled = false
        webView.isHorizontalScrollBarEnabled = false

        webView.settings.apply {
            setOffscreenPreRaster(true)
            domStorageEnabled = true
            databaseEnabled = true
            mediaPlaybackRequiresUserGesture = false
            cacheMode = WebSettings.LOAD_DEFAULT
            // High priority render thread & WebGL hardware acceleration
            @Suppress("DEPRECATION")
            setRenderPriority(WebSettings.RenderPriority.HIGH)
        }
        ViewCompat.requestApplyInsets(window.decorView)
        pushSafeAreaToWebView()
    }

    override fun onResume() {
        super.onResume()
        targetWebView?.onResume()
    }

    private fun setupMediaSession() {
        mediaSession = MediaSession(this, "RMusicSession").apply {
            setCallback(object : MediaSession.Callback() {
                override fun onMediaButtonEvent(mediaButtonIntent: Intent): Boolean {
                    val keyEvent = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        mediaButtonIntent.getParcelableExtra(Intent.EXTRA_KEY_EVENT, KeyEvent::class.java)
                    } else {
                        @Suppress("DEPRECATION")
                        mediaButtonIntent.getParcelableExtra(Intent.EXTRA_KEY_EVENT) as? KeyEvent
                    }
                    if (keyEvent != null && handleMediaKeyEvent(keyEvent)) {
                        return true
                    }
                    return super.onMediaButtonEvent(mediaButtonIntent)
                }

                override fun onPlay() { dispatchToJs("play") }
                override fun onPause() { dispatchToJs("pause") }
                override fun onSkipToNext() { dispatchToJs("next") }
                override fun onSkipToPrevious() { dispatchToJs("previous") }
                override fun onSeekTo(pos: Long) {
                    dispatchToJs("seek", pos / 1000)
                }
            })
            try {
                val mediaButtonIntent = Intent(Intent.ACTION_MEDIA_BUTTON, null, this@MainActivity, MainActivity::class.java)
                val mediaButtonPendingIntent = PendingIntent.getActivity(
                    this@MainActivity,
                    0,
                    mediaButtonIntent,
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
                )
                setMediaButtonReceiver(mediaButtonPendingIntent)
            } catch (_: Exception) {}
            setFlags(MediaSession.FLAG_HANDLES_MEDIA_BUTTONS or MediaSession.FLAG_HANDLES_TRANSPORT_CONTROLS)
            isActive = true
        }
    }

    private fun handlePlayPauseOrHookClick() {
        mediaButtonClicks++
        if (mediaButtonClicks == 1) {
            mediaButtonHandler.postDelayed(mediaButtonRunnable, 350L)
        } else if (mediaButtonClicks >= 2) {
            mediaButtonHandler.removeCallbacks(mediaButtonRunnable)
            mediaButtonClicks = 0
            dispatchToJs("next")
        }
    }

    private fun handleMediaKeyEvent(event: KeyEvent): Boolean {
        when (event.keyCode) {
            KeyEvent.KEYCODE_MEDIA_PLAY,
            KeyEvent.KEYCODE_MEDIA_PAUSE,
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE,
            KeyEvent.KEYCODE_HEADSETHOOK,
            KeyEvent.KEYCODE_MEDIA_STOP,
            KeyEvent.KEYCODE_MEDIA_NEXT,
            KeyEvent.KEYCODE_MEDIA_PREVIOUS,
            KeyEvent.KEYCODE_MEDIA_FAST_FORWARD,
            KeyEvent.KEYCODE_MEDIA_REWIND -> {
                if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                    when (event.keyCode) {
                        KeyEvent.KEYCODE_MEDIA_PLAY -> dispatchToJs("play")
                        KeyEvent.KEYCODE_MEDIA_PAUSE, KeyEvent.KEYCODE_MEDIA_STOP -> dispatchToJs("pause")
                        KeyEvent.KEYCODE_MEDIA_NEXT, KeyEvent.KEYCODE_MEDIA_FAST_FORWARD -> dispatchToJs("next")
                        KeyEvent.KEYCODE_MEDIA_PREVIOUS, KeyEvent.KEYCODE_MEDIA_REWIND -> dispatchToJs("previous")
                        KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, KeyEvent.KEYCODE_HEADSETHOOK -> handlePlayPauseOrHookClick()
                    }
                }
                return true
            }
            else -> return false
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (handleMediaKeyEvent(event)) {
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        val keyEvent = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT, KeyEvent::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT) as? KeyEvent
        }
        if (keyEvent != null) {
            handleMediaKeyEvent(keyEvent)
        }
    }

    private fun setupNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "RMusic Playback",
                NotificationManager.IMPORTANCE_LOW
            ).apply {
                description = "Foreground playback notification with lockscreen controls"
                setShowBadge(false)
                setSound(null, null)
            }
            notificationManager = getSystemService(NotificationManager::class.java)
            notificationManager?.createNotificationChannel(channel)
        } else {
            notificationManager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        }
    }

    private fun setupAudioBecomingNoisy() {
        noisyReceiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                    dispatchToJs("pause")
                }
            }
        }
    }

    private fun registerAudioBecomingNoisy() {
        if (!isNoisyReceiverRegistered && noisyReceiver != null) {
            try {
                registerReceiver(noisyReceiver, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
                isNoisyReceiverRegistered = true
            } catch (_: Exception) {}
        }
    }

    private fun unregisterAudioBecomingNoisy() {
        if (isNoisyReceiverRegistered && noisyReceiver != null) {
            try {
                unregisterReceiver(noisyReceiver)
            } catch (_: Exception) {}
            isNoisyReceiverRegistered = false
        }
    }

    fun dispatchToJs(action: String, arg: Long? = null) {
        runOnUiThread {
            val js = if (action == "like") {
                "try { const btn = document.querySelector('button[title=\"Favorite\"], button[title=\"Sukai lagu\"], button[title=\"Hapus dari Favorit\"], button[aria-label=\"Like\"]'); if (btn) { btn.click(); } else { window.dispatchEvent(new CustomEvent('plugin:core-player:like')); } } catch (_) {}"
            } else if (arg != null) {
                "try { window.__handleMediaKey && window.__handleMediaKey('$action', $arg); window.dispatchEvent(new CustomEvent('plugin:core-player:$action', { detail: $arg })); } catch (_) {}"
            } else {
                "try { window.__handleMediaKey && window.__handleMediaKey('$action'); window.dispatchEvent(new CustomEvent('plugin:core-player:$action')); } catch (_) {}"
            }
            targetWebView?.evaluateJavascript(js, null)
        }
    }

    fun updateMediaMetadata(title: String, artist: String, album: String, durationSecs: Long, isPlaying: Boolean, artworkUrl: String?) {
        try {
            lastTitle = title
            lastArtist = artist
            lastAlbum = album
            lastDurationSecs = durationSecs
            isPlayingState = isPlaying

            // Sync MediaMetadata to MediaSession
            val metadataBuilder = MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
                .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, durationSecs * 1000)

            if (currentArtworkBitmap != null) {
                metadataBuilder.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, currentArtworkBitmap)
            }
            mediaSession?.setMetadata(metadataBuilder.build())

            updateMediaPlaybackState(isPlaying, lastPositionSecs)

            // Asynchronously load artwork bitmap if URL changed (http/https only, max 5MB)
            if (artworkUrl != null && artworkUrl.isNotEmpty() && artworkUrl != lastArtworkUrl) {
                lastArtworkUrl = artworkUrl
                thread {
                    var conn: HttpURLConnection? = null
                    try {
                        val parsed = Uri.parse(artworkUrl)
                        val scheme = parsed.scheme?.lowercase()
                        if (scheme != "https" && scheme != "http") return@thread
                        if (parsed.host.isNullOrBlank()) return@thread
                        val url = URL(artworkUrl)
                        conn = url.openConnection() as HttpURLConnection
                        conn.doInput = true
                        conn.connectTimeout = 3000
                        conn.readTimeout = 3000
                        conn.connect()
                        val maxBytes = 5 * 1024 * 1024
                        if (conn.contentLength > maxBytes) return@thread
                        val rawBytes = conn.inputStream.use { stream ->
                            val out = java.io.ByteArrayOutputStream()
                            val buf = ByteArray(8192)
                            var total = 0
                            while (true) {
                                val read = stream.read(buf)
                                if (read <= 0) break
                                total += read
                                if (total > maxBytes) return@thread
                                out.write(buf, 0, read)
                            }
                            out.toByteArray()
                        }
                        val decoded = BitmapFactory.decodeByteArray(rawBytes, 0, rawBytes.size)
                        val bmp = if (decoded != null && (decoded.width > 256 || decoded.height > 256)) {
                            val scale = 256f / maxOf(decoded.width, decoded.height)
                            val scaled = Bitmap.createScaledBitmap(
                                decoded,
                                maxOf(1, (decoded.width * scale).toInt()),
                                maxOf(1, (decoded.height * scale).toInt()),
                                true
                            )
                            if (scaled !== decoded) decoded.recycle()
                            scaled
                        } else {
                            decoded
                        }
                        runOnUiThread {
                            currentArtworkBitmap = bmp
                            updateMediaMetadata(lastTitle, lastArtist, lastAlbum, lastDurationSecs, isPlayingState, null)
                        }
                    } catch (_: Exception) {} finally {
                        try { conn?.disconnect() } catch (_: Exception) {}
                    }
                }
            }

            RMusicAppWidgetProvider.updateAllWidgets(this, lastTitle, lastArtist, isPlayingState, currentArtworkBitmap)
            updateNotification()
        } catch (_: Exception) {}
    }

    fun updateMediaPlaybackState(isPlaying: Boolean, positionSecs: Long) {
        try {
            isPlayingState = isPlaying
            lastPositionSecs = positionSecs

            if (isPlaying) {
                registerAudioBecomingNoisy()
                if (!hasAudioFocus) {
                    requestAudioFocus()
                }
                try {
                    if (wakeLock?.isHeld == false) {
                        wakeLock?.acquire(12 * 60 * 60 * 1000L) // Safe 12h timeout
                    }
                } catch (_: Exception) {}
            } else {
                unregisterAudioBecomingNoisy()
                if (!resumeOnFocusGain) {
                    abandonAudioFocus()
                    try {
                        if (wakeLock?.isHeld == true) {
                            wakeLock?.release()
                        }
                    } catch (_: Exception) {}
                }
            }

            if (mediaSession?.isActive != true) {
                mediaSession?.isActive = true
            }

            val state = if (isPlaying) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED
            val actions = PlaybackState.ACTION_PLAY or
                    PlaybackState.ACTION_PAUSE or
                    PlaybackState.ACTION_PLAY_PAUSE or
                    PlaybackState.ACTION_STOP or
                    PlaybackState.ACTION_SKIP_TO_NEXT or
                    PlaybackState.ACTION_SKIP_TO_PREVIOUS or
                    PlaybackState.ACTION_SEEK_TO

            val playbackState = PlaybackState.Builder()
                .setActions(actions)
                .setState(state, positionSecs * 1000, 1.0f)
                .build()

            mediaSession?.setPlaybackState(playbackState)
            RMusicAppWidgetProvider.updateAllWidgets(this, lastTitle, lastArtist, isPlayingState, currentArtworkBitmap)
            updateNotification()
        } catch (_: Exception) {}
    }

    internal fun isCurrentlyPlaying(): Boolean = isPlayingState

    internal fun buildPlaybackNotification(): Notification? {
        return try {
            val contentIntent = PendingIntent.getActivity(
                this,
                0,
                Intent(this, MainActivity::class.java).apply { flags = Intent.FLAG_ACTIVITY_SINGLE_TOP },
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )

            val prevIntent = Intent(ACTION_PREV)
            val prevPi = PendingIntent.getBroadcast(this, 1, prevIntent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            val prevAction = Notification.Action.Builder(android.R.drawable.ic_media_previous, "Previous", prevPi).build()

            val playPauseAction = if (isPlayingState) {
                val intent = Intent(ACTION_PAUSE)
                val pi = PendingIntent.getBroadcast(this, 2, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
                Notification.Action.Builder(android.R.drawable.ic_media_pause, "Pause", pi).build()
            } else {
                val intent = Intent(ACTION_PLAY)
                val pi = PendingIntent.getBroadcast(this, 3, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
                Notification.Action.Builder(android.R.drawable.ic_media_play, "Play", pi).build()
            }

            val nextIntent = Intent(ACTION_NEXT)
            val nextPi = PendingIntent.getBroadcast(this, 4, nextIntent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            val nextAction = Notification.Action.Builder(android.R.drawable.ic_media_next, "Next", nextPi).build()

            val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                Notification.Builder(this, CHANNEL_ID)
            } else {
                @Suppress("DEPRECATION")
                Notification.Builder(this)
            }

            builder.setContentTitle(lastTitle)
                .setContentText(lastArtist)
                .setSmallIcon(android.R.drawable.ic_media_play)
                .setContentIntent(contentIntent)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setOngoing(isPlayingState)
                .addAction(prevAction)
                .addAction(playPauseAction)
                .addAction(nextAction)

            if (currentArtworkBitmap != null) {
                builder.setLargeIcon(currentArtworkBitmap)
            }

            builder.style = Notification.MediaStyle()
                .setMediaSession(mediaSession?.sessionToken)
                .setShowActionsInCompactView(0, 1, 2)

            builder.build()
        } catch (_: Exception) {
            null
        }
    }

    private fun updateNotification() {
        if (lastTitle == "RMusic" && !isPlayingState) {
            RMusicPlaybackService.stop(this)
            notificationManager?.cancel(NOTIFICATION_ID)
            return
        }

        val notif = buildPlaybackNotification() ?: return
        if (isPlayingState) {
            if (RMusicPlaybackService.isRunning) {
                notificationManager?.notify(NOTIFICATION_ID, notif)
            } else {
                RMusicPlaybackService.startForegroundPlayback(this) {
                    notificationManager?.notify(NOTIFICATION_ID, notif)
                }
            }
        } else {
            RMusicPlaybackService.demotePaused()
            notificationManager?.notify(NOTIFICATION_ID, notif)
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        if (instance == this) instance = null
        mediaButtonHandler.removeCallbacksAndMessages(null)
        abandonAudioFocus()
        try {
            unregisterReceiver(mediaActionReceiver)
        } catch (_: Exception) {}
        unregisterAudioBecomingNoisy()
        try {
            wakeLock?.let {
                if (it.isHeld) it.release()
            }
        } catch (_: Exception) {}
        RMusicPlaybackService.stop(this)
        mediaSession?.release()
        notificationManager?.cancel(NOTIFICATION_ID)
    }

    fun collectYouTubeCookies(): String {
        return try {
            val cm = CookieManager.getInstance()
            cm.flush()
            // Strictly query youtube domains; NEVER accounts.google.com or google.com
            val c1 = cm.getCookie("https://music.youtube.com") ?: ""
            val c2 = cm.getCookie("https://www.youtube.com") ?: ""
            val c3 = cm.getCookie("https://youtube.com") ?: ""
            val cookieMap = mutableMapOf<String, String>()
            listOf(c3, c2, c1).forEach { str ->
                str.split(";").forEach { part ->
                    val trimmed = part.trim()
                    val eqIdx = trimmed.indexOf('=')
                    if (eqIdx > 0) {
                        val k = trimmed.substring(0, eqIdx).trim()
                        val v = trimmed.substring(eqIdx + 1).trim()
                        if (k.isNotEmpty() && v.isNotEmpty()) {
                            cookieMap[k] = v
                        }
                    }
                }
            }
            // Strict whitelist of authentic YouTube auth & session tokens
            val allowedCookies = setOf(
                "SAPISID", "__Secure-3PAPISID", "__Secure-1PAPISID",
                "SID", "__Secure-3PSID", "__Secure-1PSID",
                "SSID", "HSID", "APISID", "LOGIN_INFO",
                "VISITOR_INFO1_LIVE", "VISITOR_PRIVACY_METADATA",
                "PREF", "YSC", "SIDCC", "__Secure-1PSIDCC",
                "__Secure-3PSIDCC", "__Secure-1PSIDTS", "__Secure-3PSIDTS",
                "__Secure-1PSIDRTS", "__Secure-3PSIDRTS", "__Secure-ROLLOUT_TOKEN",
                "__Secure-YNID"
            )
            val filteredMap = cookieMap.filterKeys { it in allowedCookies }
            filteredMap.entries.joinToString("; ") { "${it.key}=${it.value}" }
        } catch (_: Exception) {
            ""
        }
    }

    fun showYouTubeLoginDialog() {
        try {
            val dialog = Dialog(this, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
            val rootLayout = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.MATCH_PARENT
                )
                setBackgroundColor(Color.parseColor("#09090B"))
            }

            // Top action bar
            val toolbar = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(40, 48, 40, 32)
                setBackgroundColor(Color.parseColor("#121215"))
            }

            val titleView = TextView(this).apply {
                text = "Masuk Akun Google (YouTube Music)"
                setTextColor(Color.WHITE)
                textSize = 16f
                typeface = Typeface.DEFAULT_BOLD
                layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            }

            val finishBtn = Button(this).apply {
                text = "Selesai ✓"
                setTextColor(Color.parseColor("#10B981"))
                setBackgroundColor(Color.TRANSPARENT)
                textSize = 14f
                typeface = Typeface.DEFAULT_BOLD
                setOnClickListener {
                    val c = collectYouTubeCookies()
                    val hasAuth = (c.contains("LOGIN_INFO") || c.contains("__Secure-3PSID"))
                        && (c.contains("SAPISID") || c.contains("__Secure-3PAPISID") || c.contains("__Secure-1PAPISID"))
                        && (c.contains("SID") || c.contains("__Secure-3PSID"))
                    if (hasAuth) {
                        val escaped = JSONObject.quote(c)
                        targetWebView?.evaluateJavascript("window.__onYouTubeCookieCaptured ? window.__onYouTubeCookieCaptured($escaped) : null", null)
                        dialog.dismiss()
                    } else {
                        android.widget.Toast.makeText(this@MainActivity, "Sesi login belum terdeteksi. Silakan pastikan akun Google sudah masuk.", android.widget.Toast.LENGTH_SHORT).show()
                    }
                }
            }

            val closeBtn = Button(this).apply {
                text = "Tutup ✕"
                setTextColor(Color.parseColor("#A1A1AA"))
                setBackgroundColor(Color.TRANSPARENT)
                setOnClickListener { dialog.dismiss() }
            }

            toolbar.addView(titleView)
            toolbar.addView(finishBtn)
            toolbar.addView(closeBtn)
            rootLayout.addView(toolbar)

            val loginWebView = WebView(this).apply {
                layoutParams = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.MATCH_PARENT
                )
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
                settings.databaseEnabled = true
                settings.javaScriptCanOpenWindowsAutomatically = true
                settings.useWideViewPort = true
                settings.loadWithOverviewMode = true
                val rawUa = WebSettings.getDefaultUserAgent(this@MainActivity)
                val cleanUa = rawUa.replace("; wv)", ")").replace("Version/4.0 ", "")
                settings.userAgentString = cleanUa
                try {
                    if (WebViewFeature.isFeatureSupported(WebViewFeature.REQUESTED_WITH_HEADER_ALLOW_LIST)) {
                        WebSettingsCompat.setRequestedWithHeaderOriginAllowList(settings, emptySet())
                    }
                    if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) {
                        val m = Regex("Chrome/(\\d+)(?:\\.(\\d+\\.\\d+\\.\\d+))?").find(cleanUa)
                        val major = m?.groupValues?.getOrNull(1)?.takeIf { it.isNotEmpty() } ?: "135"
                        val suffix = m?.groupValues?.getOrNull(2)?.takeIf { it.isNotEmpty() } ?: "0.0.0"
                        val full = "$major.$suffix"
                        val uaMeta = UserAgentMetadata.Builder()
                            .setBrandVersionList(
                                listOf(
                                    UserAgentMetadata.BrandVersion.Builder().setBrand("Not(A:Brand").setMajorVersion("99").setFullVersion("99.0.0.0").build(),
                                    UserAgentMetadata.BrandVersion.Builder().setBrand("Chromium").setMajorVersion(major).setFullVersion(full).build(),
                                    UserAgentMetadata.BrandVersion.Builder().setBrand("Google Chrome").setMajorVersion(major).setFullVersion(full).build()
                                )
                            )
                            .setPlatform("Android")
                            .setPlatformVersion("14")
                            .setMobile(true)
                            .build()
                        WebSettingsCompat.setUserAgentMetadata(settings, uaMeta)
                    }
                } catch (_: Exception) {}

                val cm = CookieManager.getInstance()
                cm.setAcceptCookie(true)
                cm.setAcceptThirdPartyCookies(this, true)
                webChromeClient = WebChromeClient()

                fun checkAndAutoLogin() {
                    val c = collectYouTubeCookies()
                    val hasAuth = (c.contains("LOGIN_INFO") || c.contains("__Secure-3PSID"))
                        && (c.contains("SAPISID") || c.contains("__Secure-3PAPISID") || c.contains("__Secure-1PAPISID"))
                        && (c.contains("SID") || c.contains("__Secure-3PSID"))
                    if (hasAuth) {
                        val escaped = JSONObject.quote(c)
                        targetWebView?.evaluateJavascript("window.__onYouTubeCookieCaptured ? window.__onYouTubeCookieCaptured($escaped) : null", null)
                        dialog.dismiss()
                    }
                }

                webViewClient = object : WebViewClient() {
                    override fun onPageStarted(view: WebView?, url: String?, favicon: android.graphics.Bitmap?) {
                        super.onPageStarted(view, url, favicon)
                        checkAndAutoLogin()
                    }

                    override fun onPageFinished(view: WebView?, url: String?) {
                        super.onPageFinished(view, url)
                        checkAndAutoLogin()
                        if (url != null && url.contains("music.youtube.com")) {
                            view?.evaluateJavascript("(function(){try{return String(!!(window.ytcfg && window.ytcfg.get && window.ytcfg.get('LOGGED_IN')))}catch(e){return 'false';}})()".trimIndent()) { res ->
                                if (res != null && res.contains("true")) {
                                    checkAndAutoLogin()
                                }
                            }
                            Handler(Looper.getMainLooper()).postDelayed({
                                checkAndAutoLogin()
                            }, 400L)
                        }
                    }
                }
            }

            dialog.setOnKeyListener { _, keyCode, event ->
                if (keyCode == KeyEvent.KEYCODE_BACK && event.action == KeyEvent.ACTION_UP) {
                    if (loginWebView.canGoBack()) {
                        loginWebView.goBack()
                        true
                    } else {
                        dialog.dismiss()
                        true
                    }
                } else {
                    false
                }
            }

            rootLayout.addView(loginWebView)
            dialog.setContentView(rootLayout)
            dialog.show()

            loginWebView.loadUrl("https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&prompt=select_account&continue=https%3A%2F%2Fmusic.youtube.com%2F")
        } catch (e: Exception) {
            e.printStackTrace()
        }
    }

    fun queryLocalAudioFiles(folderFilter: String = ""): String {
        val result = org.json.JSONArray()
        if (!hasAudioStoragePermission()) {
            return result.toString()
        }
        val normalizedFilter = folderFilter.trim().trimEnd('/')
        val filterPrefix = if (normalizedFilter.isNotEmpty()) "$normalizedFilter/" else ""
        val seenPaths = HashSet<String>()
        val supportedExts = setOf("FLAC", "MP3", "WAV", "M4A", "OGG", "OPUS", "AAC")

        fun appendTrack(path: String, title: String?, artist: String?, album: String?, durSecs: Long, sizeBytes: Long) {
            if (path.isBlank() || !seenPaths.add(path)) return
            val ext = path.substringAfterLast('.', "").uppercase()
            if (ext !in supportedExts) return
            val item = org.json.JSONObject()
            val fallbackStem = java.io.File(path).nameWithoutExtension
            val (parsedArtist, parsedTitle) = if (fallbackStem.contains(" - ")) {
                val p = fallbackStem.split(" - ", limit = 2)
                p[0].trim() to p[1].trim()
            } else {
                "Unknown Artist" to fallbackStem
            }
            item.put("file_path", path)
            item.put("title", if (!title.isNullOrBlank()) title else parsedTitle)
            item.put("artist", if (!artist.isNullOrBlank() && artist != "<unknown>") artist else parsedArtist)
            if (!album.isNullOrBlank()) item.put("album", album)
            item.put("duration_secs", durSecs)
            item.put("file_size_bytes", sizeBytes)
            item.put("format", ext)
            result.put(item)
        }

        try {
            val uri = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
            val projection = arrayOf(
                MediaStore.Audio.Media.DATA,
                MediaStore.Audio.Media.TITLE,
                MediaStore.Audio.Media.ARTIST,
                MediaStore.Audio.Media.ALBUM,
                MediaStore.Audio.Media.DURATION,
                MediaStore.Audio.Media.SIZE
            )
            val cursor = contentResolver.query(uri, projection, null, null, "${MediaStore.Audio.Media.TITLE} ASC")
            cursor?.use {
                val dataCol = it.getColumnIndex(MediaStore.Audio.Media.DATA)
                val titleCol = it.getColumnIndex(MediaStore.Audio.Media.TITLE)
                val artistCol = it.getColumnIndex(MediaStore.Audio.Media.ARTIST)
                val albumCol = it.getColumnIndex(MediaStore.Audio.Media.ALBUM)
                val durCol = it.getColumnIndex(MediaStore.Audio.Media.DURATION)
                val sizeCol = it.getColumnIndex(MediaStore.Audio.Media.SIZE)

                if (dataCol < 0) return@use

                while (it.moveToNext()) {
                    val path = it.getString(dataCol) ?: continue
                    if (filterPrefix.isNotEmpty() && !path.startsWith(filterPrefix) && path != normalizedFilter) {
                        continue
                    }
                    appendTrack(
                        path = path,
                        title = if (titleCol >= 0) it.getString(titleCol) else null,
                        artist = if (artistCol >= 0) it.getString(artistCol) else null,
                        album = if (albumCol >= 0) it.getString(albumCol) else null,
                        durSecs = if (durCol >= 0) it.getLong(durCol) / 1000 else 0L,
                        sizeBytes = if (sizeCol >= 0) it.getLong(sizeCol) else 0L
                    )
                }
            }
        } catch (e: Exception) {
            e.printStackTrace()
        }

        // Also scan filesystem directly so freshly copied/downloaded files not yet indexed by MediaStore are found
        fun scanFilesystemDir(dir: java.io.File, depth: Int, maxDepth: Int) {
            if (depth > maxDepth || result.length() >= 5000 || !dir.isDirectory) return
            val children = dir.listFiles() ?: return
            for (child in children) {
                if (result.length() >= 5000) break
                val name = child.name
                if (name.startsWith('.')) continue
                if (child.isDirectory) {
                    scanFilesystemDir(child, depth + 1, maxDepth)
                } else if (child.isFile && child.length() > 0L) {
                    appendTrack(
                        path = child.absolutePath,
                        title = null,
                        artist = null,
                        album = child.parentFile?.name,
                        durSecs = 0L,
                        sizeBytes = child.length()
                    )
                }
            }
        }

        try {
            if (normalizedFilter.isNotEmpty()) {
                scanFilesystemDir(java.io.File(normalizedFilter), 0, 4)
            } else {
                val roots = mutableListOf(
                    Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC),
                    Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
                )
                for (d in discoverAndPrepareStorageDirs()) {
                    roots.add(java.io.File(d))
                }
                for (r in roots) {
                    if (r.exists()) scanFilesystemDir(r, 0, 3)
                }
            }
        } catch (_: Exception) {}

        return result.toString()
    }

    fun requestIgnoreBatteryOptimization() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            try {
                val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
                if (!pm.isIgnoringBatteryOptimizations(packageName)) {
                    val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                        data = Uri.parse("package:$packageName")
                    }
                    startActivity(intent)
                }
            } catch (_: Exception) {
                try {
                    startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
                } catch (_: Exception) {}
            }
        }
    }
}

class AndroidMediaBridge(private val activity: MainActivity) {
    @JavascriptInterface
    fun hasAudioPermission(): Boolean {
        return activity.hasAudioStoragePermission()
    }

    @JavascriptInterface
    fun requestAudioPermission() {
        try {
            activity.runOnUiThread {
                activity.requestAudioPermissionFromJs()
            }
        } catch (_: Exception) {}
    }

    @JavascriptInterface
    fun openAppSettings() {
        try {
            activity.runOnUiThread {
                val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
                    data = Uri.fromParts("package", activity.packageName, null)
                }
                activity.startActivity(intent)
            }
        } catch (_: Exception) {}
    }

    @JavascriptInterface
    fun pickAudioFolder() {
        try {
            activity.runOnUiThread {
                activity.launchFolderPicker()
            }
        } catch (_: Exception) {}
    }

    @JavascriptInterface
    fun queryLocalAudioFiles(): String {
        return activity.queryLocalAudioFiles("")
    }

    @JavascriptInterface
    fun queryLocalAudioFilesInFolder(folderPath: String): String {
        return activity.queryLocalAudioFiles(folderPath)
    }

    @JavascriptInterface
    fun requestIgnoreBatteryOptimization() {
        try {
            activity.runOnUiThread {
                activity.requestIgnoreBatteryOptimization()
            }
        } catch (_: Exception) {}
    }

    @JavascriptInterface
    fun openBrowser(url: String) {
        try {
            val uri = Uri.parse(url)
            val scheme = uri.scheme?.lowercase()
            if (scheme != "https" && scheme != "http") return
            if (uri.host.isNullOrBlank()) return
            val intent = Intent(Intent.ACTION_VIEW, uri)
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
        } catch (_: Exception) {}
    }

    @JavascriptInterface
    fun updateMetadata(title: String, artist: String, album: String, durationSecs: Double, isPlaying: Boolean, artworkUrl: String?) {
        try {
            activity.runOnUiThread {
                activity.updateMediaMetadata(title, artist, album, durationSecs.toLong(), isPlaying, artworkUrl)
            }
        } catch (_: Exception) {}
    }

    @JavascriptInterface
    fun updatePlaybackState(isPlaying: Boolean, positionSecs: Double) {
        try {
            activity.runOnUiThread {
                activity.updateMediaPlaybackState(isPlaying, positionSecs.toLong())
            }
        } catch (_: Exception) {}
    }

    @JavascriptInterface
    fun getAvailableStorageDirs(): String {
        val dirs = activity.discoverAndPrepareStorageDirs()
        return org.json.JSONArray(dirs).toString()
    }

    @JavascriptInterface
    fun getSafeAreaInsets(): String {
        val json = org.json.JSONObject()
        json.put("top", activity.getSafeTopDp())
        json.put("bottom", activity.getSafeBottomDp())
        return json.toString()
    }

    @JavascriptInterface
    fun openFolderInFileManager(path: String) {
        try {
            val allowedRoots = buildList {
                addAll(activity.discoverAndPrepareStorageDirs().map { java.io.File(it) })
                activity.getExternalFilesDir(null)?.let { add(it) }
                add(activity.filesDir)
                add(activity.cacheDir)
                add(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC))
                add(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS))
            }.mapNotNull { try { it.canonicalFile } catch (_: Exception) { null } }

            val candidate = java.io.File(path).canonicalFile
            if (allowedRoots.none { root -> candidate.path == root.path || candidate.path.startsWith(root.path + java.io.File.separator) }) {
                return
            }

            activity.runOnUiThread {
                try {
                    if (!candidate.exists()) candidate.mkdirs()
                    val uri = androidx.core.content.FileProvider.getUriForFile(
                        activity,
                        "${activity.packageName}.fileprovider",
                        candidate
                    )
                    val intent = Intent(Intent.ACTION_VIEW).apply {
                        setDataAndType(uri, "*/*")
                        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    }
                    activity.startActivity(Intent.createChooser(intent, "Buka di File Manager"))
                } catch (_: Exception) {
                    try {
                        val intent = Intent(Intent.ACTION_GET_CONTENT).apply {
                            type = "*/*"
                            addCategory(Intent.CATEGORY_OPENABLE)
                            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        }
                        activity.startActivity(intent)
                    } catch (__: Exception) {}
                }
            }
        } catch (_: Exception) {}
    }
}
