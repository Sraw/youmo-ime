/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.dataMadeAt
import org.fcitx.fcitx5.android.engine.rs.ffi.dataStale

/** Whether settings should say the data is old, by its releases' tags (`engine-data-20261005-3`, `words-202610`). */
object RustDataAge {
    /** Over half a year at [now], in epoch ms as [builtAt], the commit's time, which stands in where no tag has a day. */
    fun isStale(releases: List<String>, builtAt: Long, now: Long): Boolean = dataStale(releases, builtAt, now)

    /** The newest release's day in epoch ms; null where none has one. */
    fun madeAt(releases: List<String>): Long? = dataMadeAt(releases)
}
