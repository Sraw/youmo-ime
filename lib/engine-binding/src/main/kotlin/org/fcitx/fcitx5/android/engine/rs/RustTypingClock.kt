/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

/**
 * youmo-board's `TypingClock`: whether something is typed as the keys' touches need it, the engine's reports in
 * uptime ms (MotionEvent's clock). Where the library did not load nothing is guarded and no stroke is drawn.
 */
class RustTypingClock {
    private val kept = KeyPolicyDoor.Kept(9)

    /** The engine's report: something in the code area or not, at [at]. */
    fun typed(composing: Boolean, at: Long) {
        kept.call(0) { flag(composing).number(at) }
    }

    /** A key a stroke starts on tapped, its report to come. */
    fun letter() {
        kept.call(1)
    }

    /** Another field: nothing typed, no grace. */
    fun reset() {
        kept.call(2)
    }

    /** The swipes that edit do nothing now; and whether a stroke may be drawn. */
    fun read(now: Long): Pair<Boolean, Boolean> =
        kept.call(3) { number(now) }?.let { it.flag() to it.flag() } ?: (false to false)
}
