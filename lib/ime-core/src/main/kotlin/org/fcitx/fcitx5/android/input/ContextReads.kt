/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

/** The field's text around the cursor as asked for. Only the last context read asked is made, so of a burst of cursor reports one waits on the editor; none from before [forget] (maybe a password field). */
class ContextReads {

    private var asked = 0

    fun ask(): Int = ++asked

    /** Still the last asked, in the field it was asked in. */
    fun isLatest(read: Int): Boolean = read == asked

    // what was before the cursor as last read, and where the cursor was reported then
    private var text: String? = null
    private var at = -1

    fun read(before: CharSequence?, cursor: Int) {
        text = before?.toString()
        at = cursor
    }

    /** Whether [before], read only if there is what to tell it by, is other text than was last read with the cursor at [cursor]. */
    fun otherText(cursor: Int, before: () -> CharSequence?): Boolean {
        val was = text.takeIf { at == cursor }
        if (was.isNullOrEmpty()) return false
        val now = before()?.toString()
        return !now.isNullOrEmpty() && now != was
    }

    fun forget() {
        asked++
        text = null
        at = -1
    }
}
