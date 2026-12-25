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
    /** The moment (0 with no variables) and the texts of variables, made just before they are filled in. */
    class Drawn(val moment: Long, val templates: List<String>) {
        val clock: Calendar = KeyClock.calendar()
    }

    var drawn: Drawn? = null

    private var source: LiveVariables.Source? = null

    /** Null (a settings page's keyboard): they stay as drawn. */
    var live: LiveVariables? = null
        set(value) {
            if (field === value) return
            source?.none()
            field = value
            source = value?.source(redraw)
            keyboard.columns.live = value
        }

    // lists filling in variables are made anew as they move; with none, one state for good
    fun moment(): Long = resolver()?.moment(KeyClock.calendar()) ?: 0

    val stale: Boolean get() = moment() != (drawn?.moment ?: 0)

    fun built() {
        if (keyboard.isAttachedToWindow) drawn?.let { source?.show(it.templates, it.clock) }
    }

    init {
        // the view still says attached as it is told that it no longer is
        keyboard.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) {
                built()
                keyboard.columns.tellLive()
            }

            override fun onViewDetachedFromWindow(v: View) {
                source?.none()
                keyboard.columns.tellLive(false)
            }
        })
    }
}
