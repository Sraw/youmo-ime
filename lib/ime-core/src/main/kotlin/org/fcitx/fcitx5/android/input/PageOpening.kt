/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

/** Whether a page the keyboard asked for came up: a system that blocks pages opened from the background drops it with no error. Times in ms of one clock. */
class PageOpening {
    enum class Outcome {
        /** Nothing asked for, it came, or the user left: nothing to say. */
        NONE,

        /** Look again at [dueAt]. */
        WAIT,
        REFUSED,

        /** No page comes up over the lock screen: nothing to allow. */
        LOCKED,
    }

    /** When to look; null with nothing waited for. */
    var dueAt: Long? = null
        private set

    private var waitedOn = false

    /** Asked again meanwhile, the earlier look stands: taps on a button that does nothing would put it off for ever. */
    fun asked(now: Long, own: Boolean) {
        val due = now + if (own) OWN_MS else OTHER_MS
        dueAt = minOf(dueAt ?: due, due)
    }

    /** The page is there, or the keyboard went. */
    fun over() {
        dueAt = null
        waitedOn = false
    }

    fun looked(now: Long, screenOn: Boolean, locked: Boolean): Outcome {
        val due = dueAt ?: return Outcome.NONE
        if (now < due) return Outcome.WAIT
        // a look this late: the phone is too busy to judge by, so once more
        if (now - due > LATE_MS && !waitedOn) {
            waitedOn = true
            dueAt = now + OWN_MS
            return Outcome.WAIT
        }
        over()
        return if (screenOn) refused(locked) else Outcome.NONE
    }

    /** The system refused with an error. */
    fun failed(locked: Boolean): Outcome {
        over()
        return refused(locked)
    }

    private fun refused(locked: Boolean) = if (locked) Outcome.LOCKED else Outcome.REFUSED

    companion object {
        // the keyboard's process is the page's, so nothing has to start; the system waits up to 500 ms for the app below to pause
        const val OWN_MS = 1500L

        // another app's may have to start: 5 s is what Android counts as a slow cold start
        const val OTHER_MS = 5000L

        const val LATE_MS = 500L

        // their settings call it 后台弹出界面 (consumer.huawei.com/cn/support/content/zh-cn16085618 names all three)
        private val POP_UP_PERMISSION = setOf("xiaomi", "vivo", "oppo")

        fun hasPopUpPermission(manufacturer: String) = manufacturer.lowercase() in POP_UP_PERMISSION
    }
}
