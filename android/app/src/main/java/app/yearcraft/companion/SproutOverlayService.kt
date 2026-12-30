package app.yearcraft.companion

import android.app.Service
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.IBinder
import android.view.Gravity
import android.view.MotionEvent
import android.view.WindowManager
import android.widget.LinearLayout
import android.widget.TextView

/**
 * User-authorized floating Sprout overlay service (`SYSTEM_ALERT_WINDOW`).
 * Never uses Accessibility Services.
 */
class SproutOverlayService : Service() {
    private var wm: WindowManager? = null
    private var view: LinearLayout? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        wm = getSystemService(WINDOW_SERVICE) as WindowManager

        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
            PixelFormat.TRANSLUCENT
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = 80
            y = 260
        }

        val bg = GradientDrawable().apply {
            setColor(Color.parseColor("#F7F6F2"))
            cornerRadius = 36f
            setStroke(3, Color.parseColor("#2D5A43"))
        }

        val card = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = bg
            setPadding(28, 18, 28, 18)
        }

        val badge = TextView(this).apply {
            text = "●"
            textSize = 22f
            setTextColor(Color.parseColor("#2D5A43"))
            setPadding(0, 0, 16, 0)
        }
        val label = TextView(this).apply {
            text = "Sprout: Drink water & stretch!"
            textSize = 13f
            setTextColor(Color.parseColor("#1F1F1C"))
        }
        card.addView(badge)
        card.addView(label)

        var startX = 0
        var startY = 0
        var touchX = 0f
        var touchY = 0f
        card.setOnTouchListener { _, ev ->
            when (ev.action) {
                MotionEvent.ACTION_DOWN -> {
                    startX = params.x; startY = params.y
                    touchX = ev.rawX; touchY = ev.rawY
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    params.x = startX + (ev.rawX - touchX).toInt()
                    params.y = startY + (ev.rawY - touchY).toInt()
                    wm?.updateViewLayout(card, params)
                    true
                }
                else -> false
            }
        }

        view = card
        wm?.addView(card, params)
    }

    override fun onDestroy() {
        view?.let { wm?.removeView(it) }
        view = null
        super.onDestroy()
    }
}
