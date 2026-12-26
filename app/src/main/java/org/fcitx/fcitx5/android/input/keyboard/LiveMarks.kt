/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.view.View
import org.fcitx.fcitx5.android.engine.rs.RustKeyResolver
import org.fcitx.fcitx5.android.input.LiveVariables
import java.util.Calendar

/** A keyboard's marks of variables: what they were drawn for, and drawn again ([redraw]) as they say another; its columns' too. */
internal class LiveMarks(private val keyboard: BaseKeyboard, private val resolver: () -> RustKeyResolver?, private val redraw: () -> Unit) {
    /** The moment (0 with no variables) and the texts of variables, [clock] read before either was filled in. */
    class Drawn(val moment: Long, val templates: List<String>, val clock: Calendar)

    var drawn: Drawn? = null

    // while the keyboard is in a window: a board swapped out for good is held by nothing
    private var source: LiveVariables.Source? = null

    /** Null (a settings page's keyboard): they stay as drawn. */
    var live: LiveVariables? = null
        set(value) {
            if (field === value) return
            close()
            field = value
            keyboard.columns.live = value
            built()
        }

    // lists filling in variables are made anew as they move; with none, one state for good
    fun moment(): Long = resolver()?.moment(KeyClock.calendar()) ?: 0

    val stale: Boolean get() = moment() != (drawn?.moment ?: 0)

    fun built() {
        val shown = drawn?.takeIf { keyboard.isAttachedToWindow } ?: return
        if (shown.templates.isEmpty()) return source?.none() ?: Unit
        (source ?: live?.source(redraw)?.also { source = it })?.show(shown.templates, shown.clock)
    }

    private fun close() {
        source?.close()
        source = null
    }

    init {
        // the view still says attached as it is told that it no longer is
        keyboard.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) {
                built()
                keyboard.columns.tellLive()
            }

            override fun onViewDetachedFromWindow(v: View) {
                close()
                keyboard.columns.tellLive(false)
            }
        })
    }
}
