package com.oustery.terract

import android.app.Application
import com.oustery.terract.service.NotificationHelper

/** Application entry point: creates the notification channel used by [com.oustery.terract.service.TerractService]. */
class TerractApp : Application() {
    override fun onCreate() {
        super.onCreate()
        NotificationHelper.createChannel(this)
    }
}
