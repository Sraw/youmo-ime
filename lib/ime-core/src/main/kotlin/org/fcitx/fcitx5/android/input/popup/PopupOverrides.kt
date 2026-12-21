/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

import org.fcitx.fcitx5.android.host.KeyCodes

/** A long press's items as the user types them: how a text splits into them, and which cannot be one. */
object PopupOverrides {
    // \p{Z} for the full-width and no-break spaces an IME's own users type by accident
    private val whitespace = Regex("[\\s\\p{Z}]+")

    fun tokens(text: String): List<String> = text.split(whitespace).filter { it.isNotEmpty() }

    /** A popup sends a single code point as a key, so a lone private use character would act as one. */
    fun rejects(item: String): Boolean =
        item.isNotEmpty() && item.codePointCount(0, item.length) == 1 && KeyCodes.isInternal(item.codePointAt(0))
}
