/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

/** A swipe shortcut's name or text in the key's preview bubble, smaller than the letter and cut with [ELLIPSIS] where too long. */
object PreviewLabel {
    const val ELLIPSIS = "…"

    /** Far more than a bubble shows, so a cut text is told by [ELLIPSIS]. */
    const val MAX_TEXT = 40

    data class Fit(val text: String, val size: Float)
}
