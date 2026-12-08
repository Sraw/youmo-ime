/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

/** The idle bar's hint of what was just copied. */
object ClipboardHint {
    const val MS = 30_000L

    private const val CHARS = 42

    private const val BULLET = "•"

    /** Copied before the bar was made, and still worth a hint; on the wall clock. */
    fun recent(copiedAt: Long, now: Long) = now - copiedAt < MS

    /** An emoji never cut in two; [masked]: dots, one a UTF-16 unit. */
    fun preview(text: String, masked: Boolean): String =
        if (masked) BULLET.repeat(minOf(CHARS, text.length))
        else text.substring(0, text.offsetByCodePoints(0, minOf(CHARS, text.codePointCount(0, text.length))))
}
