/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

object KeyData {
    /** The boards whose file of a theme pack is not drawn in place of the app's, but becomes a layout of the user's own. */
    val LISTED = setOf("qwerty", "k14", "k18", "nine", "number", "symbols")

    /** Data a pack's layout wrote and the app's own took the place of. [key] the name it was written under, else the key's id. */
    data class Ignored(val file: String, val line: Int, val what: String, val key: String = "")
}
