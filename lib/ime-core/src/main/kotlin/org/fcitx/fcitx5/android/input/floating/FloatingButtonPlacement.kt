/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

/** Where the lone floating keyboard button goes (a hardware keyboard, nothing typed). */
object FloatingButtonPlacement {
    data class Spot(val x: Float, val y: Float)

    /** [top]/[bottom]: the band clear of the status and navigation bars. */
    data class Area(val width: Float, val height: Float, val top: Float, val bottom: Float)
}
