/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.utils

import android.app.Activity
import android.app.Application
import android.app.KeyguardManager
import android.content.ActivityNotFoundException
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.os.TransactionTooLargeException
import androidx.annotation.StringRes
import androidx.core.os.UserManagerCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.input.PageOpening
import org.fcitx.fcitx5.android.input.PageOpening.Look
import timber.log.Timber

/** Pages opened from the keyboard: one that does not come up is said above the keys. Main thread. */
object KeyboardPages : Application.ActivityLifecycleCallbacks {

    // two lines to read through
    private const val BLOCKED_MS = 6000L

    private val opening = PageOpening()
    private val main = Handler(Looper.getMainLooper())
    private val look: Runnable = Runnable {
        val seen = opening.looked(SystemClock.uptimeMillis(), appContext.getSystemService(PowerManager::class.java).isInteractive, locked())
        if (seen == Look.NOT_OPENED) sayBlocked("dropped with no error")
        lookWhenDue()
    }

    /**
     * [own]: a page of this app, waited for. Another app's is not: nothing tells an input method that it came up, as a share
     * sheet may leave the keyboard where it is. [missing]: what is said where the phone has no such page.
     */
    fun open(own: Boolean = true, @StringRes missing: Int = R.string.page_missing, start: () -> Unit) {
        // it would come up behind the lock, and put away the field an app shows over it
        if (locked()) return say(R.string.page_not_opened_locked, "the phone locked")
        try {
            start()
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            Timber.w(e, "page")
            over()
            val why = e.javaClass.simpleName
            return when {
                e is SecurityException -> sayBlocked(why)
                e is ActivityNotFoundException -> say(missing, why)
                e.cause is TransactionTooLargeException -> say(R.string.page_text_too_long, why)
                else -> say(R.string.page_failed, why)
            }
        }
        if (own) {
            opening.asked(SystemClock.uptimeMillis())
            lookWhenDue()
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

    private fun sayBlocked(why: String) =
        say(if (PageOpening.hasPopUpPermission(Build.MANUFACTURER)) R.string.page_not_opened_pop_up else R.string.page_not_opened, why, BLOCKED_MS)

    private fun say(@StringRes words: Int, why: String, ms: Long? = null) {
        Timber.i("page not opened: $why, ${Build.MANUFACTURER}")
        EngineNotices.failedIfShown(words, ms)
    }

    // the settings cannot open before the first unlock either, which may end a moment after the lock screen goes
    private fun locked() = appContext.getSystemService(KeyguardManager::class.java).isKeyguardLocked || !UserManagerCompat.isUserUnlocked(appContext)

    override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = over()
    override fun onActivityStarted(activity: Activity) = over()

    // one already in front is only paused and resumed for its new intent
    override fun onActivityResumed(activity: Activity) = over()
    override fun onActivityPaused(activity: Activity) = Unit
    override fun onActivityStopped(activity: Activity) = Unit
    override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit
    override fun onActivityDestroyed(activity: Activity) = Unit
}
