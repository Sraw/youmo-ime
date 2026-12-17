/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn

import java.util.Calendar
import java.util.SimpleTimeZone

/** The time and zone learning stamps records with: the device's or a test's. Read on the learning thread and the log-folding one. */
interface LearnClock {
    fun now(): Long

    /** The zone's offset from UTC at [at], in milliseconds. */
    fun offset(at: Long): Int

    /** The calendar [now] in [offset]'s zone, for the date and time phrases (`$year`, `rq`, `sj`, `xq`): a replay uses its clock's, never the system's. */
    fun calendar(): Calendar {
        val at = now()
        return Calendar.getInstance(SimpleTimeZone(offset(at), "learn")).apply { timeInMillis = at }
    }
}
