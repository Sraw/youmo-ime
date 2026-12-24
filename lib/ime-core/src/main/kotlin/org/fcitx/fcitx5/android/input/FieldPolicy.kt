/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.input.editing.FieldWritten

/** What the keyboard may do with the field's text: [sensitive] reads nothing for the engine or [written]; a [password] gets nothing paired or spoken. */
class FieldPolicy(private val written: FieldWritten) {

    var password = false
        private set

    var sensitive = false
        private set

    // no field between finish() and the next focus(): a read queued in the one before reads nothing
    private var focused = false

    private var field: String? = null

    /** Whether it is another field; the same one again (a WebView restart, back from another app) is checked by the context. */
    fun focusAnother(name: String, password: Boolean, sensitive: Boolean): Boolean {
        this.password = password
        this.sensitive = sensitive || password
        focused = true
        written.focus(name.takeUnless { this.sensitive })
        return (name != field).also { field = name }
    }

    private var inputMethod: String? = null

    /** fcitx resets the session it activates, leaving its journal unverified, so the field is told anew; not with no field focused. */
    fun inputMethodChanged(im: String): Boolean = (focused && im != inputMethod).also { inputMethod = im }

    /**
     * Null with no field focused; empty where [sensitive] or unreadable, so the engine knows it does not know. [before]
     * and [after] are read on every report of a non-[sensitive] field, so what was written can be checked. Of a message
     * sent only that it was is told ([Action.Context.cleared]), never its text.
     */
    fun told(before: () -> CharSequence?, after: () -> CharSequence?, started: Boolean = false, selected: Boolean = false): Action.Context? {
        if (!focused) return null
        val read = if (sensitive) null else before()?.toString()
        val following = if (sensitive) null else after()?.toString()
        val cleared = read?.isEmpty() == true && following?.isEmpty() == true && written.holds()
        if (!read.isNullOrEmpty()) written.shown(read) else if (read != null && !following.isNullOrEmpty()) written.cut()
        return Action.Context(
            before = read.orEmpty(),
            cleared = cleared,
            host = true,
            started = started,
            after = following,
            selected = selected,
            said = read != null,
        )
    }
}
