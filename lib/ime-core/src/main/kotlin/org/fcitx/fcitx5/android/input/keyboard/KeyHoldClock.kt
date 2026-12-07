/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/**
 * A held key's long press and repeat, as times rather than timers: the platform calls [tick] once [wakeAt] comes
 * (no wake while it is [NEVER]), so a replay on a virtual clock and the Rust port decide alike.
 */
class KeyHoldClock {

    /** Uptime ms the platform is to [tick] at; [NEVER] for none. */
    val wakeAt: Long get() = minOf(longPressAt, repeatAt)

    private var longPressAt = NEVER
    private var repeatAt = NEVER

    /** The first repeat came due; stays so until [stop], a [down] leaves it (a second finger on the key). */
    var repeatStarted = false
        private set

    /** A repeat is to come. */
    val repeatArmed: Boolean get() = repeatAt != NEVER

    /** Arms the ones asked for anew; the other stays as it was. */
    fun down(nowMs: Long, delayMs: Long, longPress: Boolean, repeat: Boolean) {
        if (longPress) longPressAt = nowMs + delayMs
        if (repeat) repeatAt = nowMs + delayMs
    }

    fun cancelLongPress() {
        longPressAt = NEVER
    }

    fun cancelRepeat() {
        repeatAt = NEVER
    }

    fun stop() {
        cancelLongPress()
        cancelRepeat()
        repeatStarted = false
    }

    /**
     * What came due by [nowMs]: [LONG_PRESS] and [REPEAT] bits, the long press first as it was armed first.
     * A repeat is due again [REPEAT_MS] after this tick unless [cancelRepeat] is called, as when the key can repeat no more.
     */
    fun tick(nowMs: Long): Int {
        var due = 0
        if (longPressAt <= nowMs) {
            longPressAt = NEVER
            due = due or LONG_PRESS
        }
        if (repeatAt <= nowMs) {
            repeatStarted = true
            repeatAt = nowMs + REPEAT_MS
            due = due or REPEAT
        }
        return due
    }

    companion object {
        const val NEVER = Long.MAX_VALUE
        const val LONG_PRESS = 1
        const val REPEAT = 2
        const val REPEAT_MS = 50L
    }
}
