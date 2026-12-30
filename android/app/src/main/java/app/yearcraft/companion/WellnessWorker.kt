package app.yearcraft.companion

import android.content.Context
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.work.Worker
import androidx.work.WorkerParameters

class WellnessWorker(appContext: Context, params: WorkerParameters) : Worker(appContext, params) {
    override fun doWork(): Result {
        val prompts = listOf(
            "Did you drink a glass of water?",
            "Take 30 seconds to roll your shoulders & stretch.",
            "Look 20 feet away for 20 seconds to rest your eyes.",
            "Quick pause — how are you feeling right now?"
        )
        val msg = prompts[(System.currentTimeMillis() / 60000L).toInt().mod(prompts.size)]
        val notif = NotificationCompat.Builder(applicationContext, MainActivity.CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .setContentTitle("Year Craft · Sprout")
            .setContentText(msg)
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .setAutoCancel(true)
            .build()

        return try {
            NotificationManagerCompat.from(applicationContext).notify(2027, notif)
            Result.success()
        } catch (_: SecurityException) {
            Result.success()
        }
    }
}
