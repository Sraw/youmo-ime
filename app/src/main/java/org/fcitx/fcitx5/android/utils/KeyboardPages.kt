/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.utils

import android.app.Activity
import android.app.Application
import android.app.KeyguardManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.input.PageOpening
import org.fcitx.fcitx5.android.input.PageOpening.Outcome
import timber.log.Timber

/** Pages opened from the keyboard: one the system keeps from coming up is said above the keys. Main thread. */
object KeyboardPages : Application.ActivityLifecycleCallbacks {

    // two lines to read through
    private const val NOTICE_MS = 6000L

    private val opening = PageOpening()
    private val main = Handler(Looper.getMainLooper())
    private val look = Runnable {
        told(opening.looked(SystemClock.uptimeMillis(), appContext.getSystemService(PowerManager::class.java).isInteractive, locked()))
    }

    /** [own]: a page of this app, whose coming up is seen; another app's is told by the keyboard going. */
    fun open(own: Boolean = true, start: () -> Unit) {
        opening.asked(SystemClock.uptimeMillis(), own)
        lookWhenDue()
        try {
            start()
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            Timber.w(e, "page refused")
            told(opening.failed(locked()))
        }
    }

    /** The page is up, or the keyboard gone. */
    fun over() {
        opening.over()
        lookWhenDue()
    }

    private fun lookWhenDue() {
        main.removeCallbacks(look)
        opening.dueAt?.let { main.postAtTime(look, it) }
    }

    private fun told(outcome: Outcome) {
        lookWhenDue()
        val id = when (outcome) {
            Outcome.NONE, Outcome.WAIT -> return
            Outcome.LOCKED -> R.string.page_not_opened_locked
            Outcome.REFUSED -> if (PageOpening.hasPopUpPermission(Build.MANUFACTURER)) R.string.page_not_opened_pop_up else R.string.page_not_opened
        }
        Timber.i("page not opened: $outcome")
        EngineNotices.failedIfShown(id, NOTICE_MS)
    }

    private fun locked() = appContext.getSystemService(KeyguardManager::class.java).isKeyguardLocked

    override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = over()
    override fun onActivityStarted(activity: Activity) = over()

    // one already in front is only paused and resumed for its new intent
    override fun onActivityResumed(activity: Activity) = over()
    override fun onActivityPaused(activity: Activity) = Unit
    override fun onActivityStopped(activity: Activity) = Unit
    override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit
    override fun onActivityDestroyed(activity: Activity) = Unit
}
