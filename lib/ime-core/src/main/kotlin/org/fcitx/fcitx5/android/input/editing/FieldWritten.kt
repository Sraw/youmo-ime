/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.editing

/**
 * Whether what was written in each field is there still, as far as is known: one read empty that held some was cleared
 * by its app, a chat's message sent. A count for the last [apps] fields, never the text, and none of a sensitive field;
 * not read back each key (a round trip each).
 */
class FieldWritten(private val apps: Int = APPS) {

    // code points before the cursor, in order of use; past `apps`, the first goes
    private val written = object : LinkedHashMap<String, Int>(apps, LOAD, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Int>?) = size > apps
    }
    private var app: String? = null

    /** Null: one of which nothing is to be kept. */
    fun focus(app: String?) {
        this.app = app
    }

    /** Whether something written in the field, however long ago, is there still as far as is known. */
    fun holds(): Boolean = written.entries.any { (field, count) -> field == app && count > 0 }

    /** [before] is what the field says is before the cursor, not empty. */
    fun shown(before: String) {
        written[app ?: return] = codePoints(before)
    }

    /** The cursor after its first [cursor] units ([text]'s end for -1). */
    fun committed(text: String, cursor: Int = -1) {
        val app = app ?: return
        val typed = if (cursor in 0 until text.length) text.substring(0, cursor) else text
        if (typed.isNotEmpty()) written[app] = (written[app] ?: 0) + codePoints(typed)
    }

    /** Of unknown length: nothing is known to be left. */
    fun cut() {
        written.remove(app ?: return)
    }

    fun deleted(codePoints: Int = 1) {
        if (holds()) app?.let { written[it] = (written.getValue(it) - codePoints).coerceAtLeast(0) }
    }

    /** The selection, or the code point before the cursor. */
    fun backspace(start: Int, end: Int) {
        if (start != end) cut() else if (start > 0) deleted()
    }

    private fun codePoints(text: String) = text.codePointCount(0, text.length)

    companion object {
        const val APPS = 8
        private const val LOAD = 0.75f

        /** What it says of itself tells apart the fields one view holds (Compose, a browser). */
        fun field(app: String?, id: Int, type: Int, name: String?, hint: CharSequence?): String =
            "$app#$id#$type#${name.orEmpty()}#${hint ?: ""}"
    }
}
