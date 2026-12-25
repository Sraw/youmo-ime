/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

/** The text before the cursor as a character's first stroke began, which nothing changes while it is written: by it a page's next box is told. */
class InkField {

    private var character = 0
    private var text: String? = null
    private var at = -1

    /** Another character: its number, for [read]. */
    fun begins(): Int {
        text = null
        return ++character
    }

    /** The box is left: its text is kept no longer, and one still being read is dropped. */
    fun ends() {
        begins()
    }

    /** What was read for [character], the cursor at [cursor] before and after; late for one since begun, it says nothing. */
    fun read(character: Int, before: CharSequence?, cursor: Int) {
        if (character != this.character) return
        text = before?.toString()
        at = cursor
    }

    val known: Boolean get() = !text.isNullOrEmpty()

    /** Whether [before] is surely another box's text. Not known is no: losing the ink of one's own box is worse. */
    fun other(cursor: Int, before: () -> CharSequence?): Boolean {
        if (!known || at != cursor) return false
        val now = before()?.toString()
        return !now.isNullOrEmpty() && now != text
    }
}
