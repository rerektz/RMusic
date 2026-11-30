package com.rmusic.stream

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.content.ContextCompat

class RMusicPlaybackService : Service() {

    companion object {
        const val ACTION_START_OR_UPDATE = "com.rmusic.stream.SERVICE_START_OR_UPDATE"
        const val ACTION_STOP = "com.rmusic.stream.SERVICE_STOP"

        @Volatile
        var activeService: RMusicPlaybackService? = null
            private set

        val isRunning: Boolean
            get() = activeService != null

        fun startForegroundPlayback(context: Context, fallbackNotify: () -> Unit) {
            try {
                val intent = Intent(context, RMusicPlaybackService::class.java).apply {
                    action = ACTION_START_OR_UPDATE
                }
                ContextCompat.startForegroundService(context, intent)
            } catch (_: Exception) {
                fallbackNotify()
            }
        }

        fun demotePaused() {
            val svc = activeService ?: return
            try {
                svc.stopForeground(STOP_FOREGROUND_DETACH)
                svc.stopSelf()
            } catch (_: Exception) {}
        }

        fun stop(context: Context) {
            activeService?.let { svc ->
                try {
                    svc.stopForeground(STOP_FOREGROUND_REMOVE)
                    svc.stopSelf()
                } catch (_: Exception) {}
            }
            try {
                context.stopService(Intent(context, RMusicPlaybackService::class.java))
            } catch (_: Exception) {}
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        activeService = this
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            try {
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
            } catch (_: Exception) {}
            return START_NOT_STICKY
        }

        val notification = MainActivity.instance?.buildPlaybackNotification()
            ?: buildMinimalFallbackNotification()

        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(
                    MainActivity.NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
                )
            } else {
                startForeground(MainActivity.NOTIFICATION_ID, notification)
            }
        } catch (_: Exception) {
            stopSelf()
            return START_NOT_STICKY
        }

        if (MainActivity.instance?.isCurrentlyPlaying() == false) {
            try {
                stopForeground(STOP_FOREGROUND_DETACH)
                val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
                nm?.notify(MainActivity.NOTIFICATION_ID, notification)
                stopSelf()
            } catch (_: Exception) {}
        }

        return START_NOT_STICKY
    }

    override fun onDestroy() {
        if (activeService === this) {
            activeService = null
        }
        super.onDestroy()
    }

    private fun buildMinimalFallbackNotification(): Notification {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && nm != null) {
            if (nm.getNotificationChannel(MainActivity.CHANNEL_ID) == null) {
                val ch = NotificationChannel(
                    MainActivity.CHANNEL_ID,
                    "RMusic Playback",
                    NotificationManager.IMPORTANCE_LOW
                ).apply {
                    description = "Foreground playback notification with lockscreen controls"
                    setShowBadge(false)
                    setSound(null, null)
                }
                nm.createNotificationChannel(ch)
            }
        }
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, MainActivity.CHANNEL_ID)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }
        return builder
            .setContentTitle("RMusic")
            .setContentText("Memutar audio di latar belakang")
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setOngoing(true)
            .build()
    }
}
