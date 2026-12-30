package app.yearcraft.companion

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.Gravity
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import java.util.concurrent.TimeUnit

class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ensureNotificationChannel()
        requestNotificationPermission()

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(64, 96, 64, 96)
            setBackgroundColor(Color.parseColor("#F7F6F2"))
        }

        val title = TextView(this).apply {
            text = "Year Craft · Sprout"
            textSize = 24f
            setTextColor(Color.parseColor("#1F1F1C"))
            gravity = Gravity.CENTER
        }
        val subtitle = TextView(this).apply {
            text = "Gentle hydration, stretching, eye-rest & mood reminders."
            textSize = 14f
            setTextColor(Color.parseColor("#585751"))
            gravity = Gravity.CENTER
            setPadding(0, 16, 0, 48)
        }

        val overlayBtn = makeButton("Show Floating Sprout", "#2D5A43", "#FFFFFF") {
            if (Settings.canDrawOverlays(this)) {
                startService(Intent(this, SproutOverlayService::class.java))
            } else {
                startActivity(
                    Intent(
                        Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                        Uri.parse("package:$packageName")
                    )
                )
            }
        }

        val hideBtn = makeButton("Hide Floating Sprout", "#FFFFFF", "#1F1F1C") {
            stopService(Intent(this, SproutOverlayService::class.java))
        }

        val scheduleBtn = makeButton("Schedule Reminders (30m)", "#FFFFFF", "#1F1F1C") {
            val req = PeriodicWorkRequestBuilder<WellnessWorker>(30, TimeUnit.MINUTES).build()
            WorkManager.getInstance(this).enqueueUniquePeriodicWork(
                "yc_wellness_reminders",
                ExistingPeriodicWorkPolicy.KEEP,
                req
            )
            title.text = "Reminders Scheduled ✓"
        }

        root.addView(title)
        root.addView(subtitle)
        root.addView(overlayBtn)
        root.addView(hideBtn)
        root.addView(scheduleBtn)
        setContentView(root)
    }

    private fun makeButton(label: String, bgHex: String, fgHex: String, onClick: () -> Unit): Button {
        val bg = GradientDrawable().apply {
            setColor(Color.parseColor(bgHex))
            cornerRadius = 24f
            setStroke(2, Color.parseColor("#D4CFC3"))
        }
        val lp = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        ).apply { setMargins(0, 16, 0, 16) }
        return Button(this).apply {
            text = label
            setTextColor(Color.parseColor(fgHex))
            background = bg
            isAllCaps = false
            layoutParams = lp
            setPadding(32, 28, 32, 28)
            setOnClickListener { onClick() }
        }
    }

    private fun ensureNotificationChannel() {
        val ch = NotificationChannel(
            CHANNEL_ID,
            "Wellness Reminders",
            NotificationManager.IMPORTANCE_DEFAULT
        ).apply {
            description = "Hydration, stretching, eye-rest, and mood check-in reminders."
        }
        getSystemService(NotificationManager::class.java).createNotificationChannel(ch)
    }

    private fun requestNotificationPermission() {
        if (Build.VERSION.SDK_INT >= 33) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED
            ) {
                ActivityCompat.requestPermissions(
                    this,
                    arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                    1001
                )
            }
        }
    }

    companion object {
        const val CHANNEL_ID = "yearcraft_wellness"
    }
}
