/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

/** Whether a page of the app's the keyboard asked for came up: some systems drop one opened from the background with no error. Times in ms of one clock. */
class PageOpening {
    enum class Look {
        /** Nothing waited for, it came, or the user left. */
        NONE,

        /** Look again at [dueAt]. */
        WAIT,
        NOT_OPENED,
    }

    /** When to look; null with nothing waited for. */
    var dueAt: Long? = null
        private set

    private var waitedOn = false

    /** Asked again meanwhile, the earlier look stands: taps on a button that does nothing would put it off for ever. */
    fun asked(now: Long) {
        if (dueAt == null) dueAt = now + COMES_UP_MS
    }

    /** The page is there, or the keyboard went. */
    fun over() {
        dueAt = null
        waitedOn = false
    }

    fun looked(now: Long, screenOn: Boolean, locked: Boolean): Look {
        val due = dueAt ?: return Look.NONE
        if (now < due) return Look.WAIT
        // a look this late: the phone is too busy to judge by, so once more
        if (now - due > LATE_MS && !waitedOn) {
            waitedOn = true
            dueAt = now + COMES_UP_MS
            return Look.WAIT
        }
        over()
        return if (screenOn && !locked) Look.NOT_OPENED else Look.NONE
    }

    companion object {
        // the keyboard's process is the page's, so nothing has to start; the system waits up to 500 ms for the app below to pause
        const val COMES_UP_MS = 1500L

        const val LATE_MS = 500L

        // consumer.huawei.com/cn/support/content/zh-cn16085618 gives 后台弹出界面 in the settings of these three; OnePlus and
        // realme, makers of their own here, are not in it
        private val POP_UP_PERMISSION = setOf("xiaomi", "vivo", "oppo")

        fun hasPopUpPermission(manufacturer: String) = manufacturer.lowercase() in POP_UP_PERMISSION
    }
}
