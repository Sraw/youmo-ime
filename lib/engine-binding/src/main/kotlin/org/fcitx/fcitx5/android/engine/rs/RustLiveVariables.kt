/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.engine.rs.ffi.RustLiveTexts
import java.util.Calendar

/** What is on screen of variables, by number; [turn] says whose texts are others now. Where the library does not load nothing moves. */
class RustLiveVariables(private val calendar: () -> Calendar) {
    private val texts = try {
        RustLiveTexts()
    } catch (e: LinkageError) {
        CoreLog.e("the live texts' library did not load: $e")
        null
    }

    private val shown = HashSet<Int>()

    /** Filled in at [clock], read before. */
    fun show(by: Int, templates: List<String>, clock: Calendar) {
        // most of what is drawn has none: nothing crosses for it
        if (templates.isEmpty()) {
            if (!shown.remove(by)) return
        } else {
            shown += by
        }
        texts?.show("$by", templates.map { it.wellFormed() }, clockNumber(clock))
    }

    fun seen(on: Boolean) {
        texts?.seen(on)
    }

    fun turn(): List<Int> = texts?.turn(clockNumber(calendar())).orEmpty().map { it.toInt() }

    /** Null: no timer. */
    fun wait(): Long? = if (shown.isEmpty()) null else texts?.wait(calendar().timeInMillis)?.takeIf { it >= 0 }
}
