/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.editing

/** What a field is known by where what was written in it is kept (the board's `FieldWritten`). */
object FieldWritten {
    /** What it says of itself tells apart the fields one view holds (Compose, a browser). */
    fun field(app: String?, id: Int, type: Int, name: String?, hint: CharSequence?): String =
        "$app#$id#$type#${name.orEmpty()}#${hint ?: ""}"
}
