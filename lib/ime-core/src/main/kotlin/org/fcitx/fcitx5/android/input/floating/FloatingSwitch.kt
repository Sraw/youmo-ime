/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

/** The floating keyboard swapped for the docked one, and back: the view is made anew, and shrinks from the docked one or is grabbed by its handle. */
object FloatingSwitch {
    /** In the input view. */
    data class Bounds(val left: Float, val top: Float, val width: Float, val height: Float)

    /** [ended]: the finger lifted before, its place kept at once. */
    data class Grab(val x: Float, val y: Float, val from: Bounds, val underFinger: Boolean, val ended: Boolean = false)

    sealed interface Layout {
        data object Spot : Layout
        data object Sliding : Layout
        data class Placed(val grab: Grab) : Layout
    }

    enum class Dock { Now, Slide, Sliding }
}
