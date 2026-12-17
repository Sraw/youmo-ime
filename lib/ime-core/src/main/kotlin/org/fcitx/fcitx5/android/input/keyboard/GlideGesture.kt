/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** How far a finger goes before it glides: in keys across, in key heights down. */
object GlideGesture {
    const val ACROSS = 0.8f
    const val DOWN = 1.6f

    /** Their keys as tall as the next row is far, a digit key's swipe shorter still. */
    const val NINE_KEYS_DOWN = 0.8f
}
