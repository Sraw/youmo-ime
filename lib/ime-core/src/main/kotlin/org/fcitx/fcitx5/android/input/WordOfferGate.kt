/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.engine.session.OfferedWord

/** When a table's offered words go up on the notice strip, and when they count as seen. */
object WordOfferGate {
    /** Offer [id]'s words to show, each with its index there, which a tap names. */
    data class Due(val id: Int, val words: List<IndexedValue<OfferedWord>>)

    /** Longer than between characters typed on, shorter than stopping to look. */
    const val PAUSE_MS = 800L

    /** Up this long, an offer was read and left: not offered again in the field. */
    const val SEEN_MS = 1000L
}
