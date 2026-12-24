package com.rmusic.stream

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.os.Build
import android.os.Bundle
import android.util.SizeF
import android.widget.RemoteViews

class RMusicAppWidgetProvider : AppWidgetProvider() {

    override fun onUpdate(context: Context, appWidgetManager: AppWidgetManager, appWidgetIds: IntArray) {
        super.onUpdate(context, appWidgetManager, appWidgetIds)
        for (appWidgetId in appWidgetIds) {
            updateAppWidget(context, appWidgetManager, appWidgetId)
        }
    }

    override fun onAppWidgetOptionsChanged(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetId: Int,
        newOptions: Bundle
    ) {
        super.onAppWidgetOptionsChanged(context, appWidgetManager, appWidgetId, newOptions)
        updateAppWidget(context, appWidgetManager, appWidgetId)
    }

    override fun onReceive(context: Context, intent: Intent) {
        super.onReceive(context, intent)
        val action = intent.action ?: return
        if (action == AppWidgetManager.ACTION_APPWIDGET_UPDATE ||
            action == AppWidgetManager.ACTION_APPWIDGET_OPTIONS_CHANGED ||
            action == AppWidgetManager.ACTION_APPWIDGET_ENABLED ||
            action == AppWidgetManager.ACTION_APPWIDGET_DISABLED ||
            action == AppWidgetManager.ACTION_APPWIDGET_DELETED
        ) {
            return
        }
        // Reject custom playback/like intents not signed by our internal widget PendingIntent token.
        val expected = getOrCreateWidgetToken(context)
        if (intent.getStringExtra(EXTRA_WIDGET_TOKEN) != expected) {
            return
        }
        when (action) {
            MainActivity.ACTION_PLAY -> {
                isPlaying = true
                if (MainActivity.instance != null) {
                    MainActivity.instance?.dispatchToJs("play")
                } else {
                    launchMainActivity(context)
                }
                updateAllWidgets(context)
            }
            MainActivity.ACTION_PAUSE -> {
                isPlaying = false
                MainActivity.instance?.dispatchToJs("pause")
                updateAllWidgets(context)
            }
            MainActivity.ACTION_NEXT -> {
                MainActivity.instance?.dispatchToJs("next")
            }
            MainActivity.ACTION_PREV -> {
                MainActivity.instance?.dispatchToJs("previous")
            }
            MainActivity.ACTION_LIKE -> {
                val act = MainActivity.instance
                if (act != null) {
                    isLiked = !isLiked
                    act.dispatchToJs("like")
                    updateAllWidgets(context)
                }
            }
        }
    }

    private fun launchMainActivity(context: Context) {
        try {
            val launchIntent = context.packageManager.getLaunchIntentForPackage(context.packageName)?.apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED
            }
            if (launchIntent != null) {
                context.startActivity(launchIntent)
            }
        } catch (_: Exception) {}
    }

    companion object {
        private const val PREFS_NAME = "rmusic_widget_prefs"
        private const val KEY_TOKEN = "widget_action_token"
        private const val EXTRA_WIDGET_TOKEN = "rmusic_widget_token"

        private fun getOrCreateWidgetToken(context: Context): String {
            val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            prefs.getString(KEY_TOKEN, null)?.takeIf { it.length >= 32 }?.let { return it }
            val bytes = ByteArray(16)
            java.security.SecureRandom().nextBytes(bytes)
            val token = bytes.joinToString("") { "%02x".format(it) }
            prefs.edit().putString(KEY_TOKEN, token).apply()
            return token
        }

        var currentTitle: String = "RMusic"
        var currentArtist: String = "Not Playing"
        var isPlaying: Boolean = false
        var currentArtwork: Bitmap? = null
        private var roundedArtwork: Bitmap? = null
        var isLiked: Boolean = false

        fun setPlaybackInfo(
            title: String,
            artist: String,
            playing: Boolean,
            artwork: Bitmap?
        ) {
            currentTitle = if (title.isBlank()) "RMusic" else title
            currentArtist = if (artist.isBlank()) "Not Playing" else artist
            isPlaying = playing
            if (artwork != currentArtwork) {
                currentArtwork = artwork
                roundedArtwork = artwork?.let { roundCorners(it, 10f) }
            }
        }

        fun updateAllWidgets(context: Context) {
            try {
                val appWidgetManager = AppWidgetManager.getInstance(context)
                val widgetComponent = ComponentName(context, RMusicAppWidgetProvider::class.java)
                val appWidgetIds = appWidgetManager.getAppWidgetIds(widgetComponent)
                for (id in appWidgetIds) {
                    updateAppWidget(context, appWidgetManager, id)
                }
            } catch (_: Exception) {}
        }

        fun updateAllWidgets(
            context: Context,
            title: String,
            artist: String,
            playing: Boolean,
            artwork: Bitmap?
        ) {
            setPlaybackInfo(title, artist, playing, artwork)
            updateAllWidgets(context)
        }

        fun updateAppWidget(context: Context, appWidgetManager: AppWidgetManager, appWidgetId: Int) {
            try {
                val remoteViews = buildResponsiveRemoteViews(context, appWidgetManager, appWidgetId)
                appWidgetManager.updateAppWidget(appWidgetId, remoteViews)
            } catch (_: Exception) {}
        }

        private fun buildResponsiveRemoteViews(
            context: Context,
            appWidgetManager: AppWidgetManager,
            appWidgetId: Int
        ): RemoteViews {
            val views4x1 = createRemoteViews(context, R.layout.widget_rmusic_4x1)
            val views4x2 = createRemoteViews(context, R.layout.widget_rmusic_4x2)

            return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                RemoteViews(
                    mapOf(
                        SizeF(180f, 40f) to views4x1,
                        SizeF(180f, 100f) to views4x2
                    )
                )
            } else {
                val options = appWidgetManager.getAppWidgetOptions(appWidgetId)
                val minHeight = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 0) ?: 0
                if (minHeight >= 90) views4x2 else views4x1
            }
        }

        private fun createRemoteViews(context: Context, layoutId: Int): RemoteViews {
            val views = RemoteViews(context.packageName, layoutId)

            // 1. Title and Artist
            views.setTextViewText(R.id.widget_title, currentTitle)
            views.setTextViewText(R.id.widget_artist, currentArtist)

            // 2. Play/Pause state and icon
            val playPauseIcon = if (isPlaying) R.drawable.ic_widget_pause_dark else R.drawable.ic_widget_play_dark
            views.setImageViewResource(R.id.widget_btn_play_pause, playPauseIcon)

            // 3. Like state
            val heartIcon = if (isLiked) R.drawable.ic_widget_heart_filled else R.drawable.ic_widget_heart
            views.setImageViewResource(R.id.widget_btn_like, heartIcon)

            // 4. Album art
            if (roundedArtwork != null) {
                views.setImageViewBitmap(R.id.widget_album_art, roundedArtwork)
            } else {
                views.setImageViewResource(R.id.widget_album_art, R.drawable.ic_widget_music_note)
            }

            // 5. Open MainActivity on widget body tap
            val launchIntent = Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            }
            val mainPendingIntent = PendingIntent.getActivity(
                context,
                0,
                launchIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
            views.setOnClickPendingIntent(R.id.widget_root, mainPendingIntent)

            // 6. Playback controls PendingIntents
            views.setOnClickPendingIntent(
                R.id.widget_btn_prev,
                createBroadcastPendingIntent(context, MainActivity.ACTION_PREV, 101)
            )

            val playPauseAction = if (isPlaying) MainActivity.ACTION_PAUSE else MainActivity.ACTION_PLAY
            views.setOnClickPendingIntent(
                R.id.widget_btn_play_pause,
                createBroadcastPendingIntent(context, playPauseAction, 102)
            )

            views.setOnClickPendingIntent(
                R.id.widget_btn_next,
                createBroadcastPendingIntent(context, MainActivity.ACTION_NEXT, 103)
            )

            views.setOnClickPendingIntent(
                R.id.widget_btn_like,
                createBroadcastPendingIntent(context, MainActivity.ACTION_LIKE, 104)
            )

            return views
        }

        private fun createBroadcastPendingIntent(context: Context, action: String, requestCode: Int): PendingIntent {
            val intent = Intent(context, RMusicAppWidgetProvider::class.java).apply {
                this.action = action
                setPackage(context.packageName)
                putExtra(EXTRA_WIDGET_TOKEN, getOrCreateWidgetToken(context))
            }
            return PendingIntent.getBroadcast(
                context,
                requestCode,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
        }

        private fun roundCorners(bitmap: Bitmap, cornerRadiusDp: Float): Bitmap {
            return try {
                val density = 3.0f
                val radius = cornerRadiusDp * density
                val output = Bitmap.createBitmap(bitmap.width, bitmap.height, Bitmap.Config.ARGB_8888)
                val canvas = Canvas(output)
                val paint = Paint().apply {
                    isAntiAlias = true
                    shader = BitmapShader(bitmap, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
                }
                val rect = RectF(0f, 0f, bitmap.width.toFloat(), bitmap.height.toFloat())
                canvas.drawRoundRect(rect, radius, radius, paint)
                output
            } catch (_: Exception) {
                bitmap
            }
        }
    }
}
