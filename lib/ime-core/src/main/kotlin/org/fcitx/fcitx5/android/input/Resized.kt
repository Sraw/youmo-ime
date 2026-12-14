/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

/**
 * The window changed size under the keyboard (folded, unfolded, turned, a resizable display): what becomes of each
 * piece of its state. Rust's board/src/resized.rs is the rule every platform follows; this holds the same answers.
 */
object Resized {

    enum class Fate {
        /** As it was: the size is not the user's doing. */
        KEPT,

        /** As the system's touch cancel: nothing typed, nothing deleted. */
        CANCELLED,

        /** Laid out for the old size, its places mean nothing now. */
        CLOSED,
    }

    enum class Part(val fate: Fate) {
        CODE(Fate.KEPT),
        CANDIDATE_PAGE(Fate.KEPT),
        LEARNING(Fate.KEPT),
        HELD_KEY(Fate.CANCELLED),
        LONG_PRESS_POPUP(Fate.CANCELLED),
        GLIDE(Fate.CANCELLED),
        STROKE(Fate.CANCELLED),
        SPACE_CURSOR(Fate.CANCELLED),
        CANDIDATE_MENU(Fate.CLOSED),
        EXPANDED_CANDIDATES(Fate.CLOSED),
        EMOJI_TONES(Fate.CLOSED),
    }

    /**
     * A configuration [diff] that only resized the window: some of [size] changed and nothing else but [ignored].
     * Anything more (the density, the locale, the font scale) is the system's full restart.
     */
    fun only(diff: Int, size: Int, ignored: Int): Boolean = diff and size != 0 && diff and (size or ignored).inv() == 0

    /**
     * An app that remakes its screen for the new size finishes the input, hides and shows the keyboard and starts its same
     * field anew; another restarts the field in place. The engine's code is kept through all of it for [withinMs] after the
     * resize (the host keeps it, as a field restarted in place), and taken away where another field starts.
     */
    class Kept(private val withinMs: Long) {
        private var field: Any? = null
        private var until = 0L
        private var held = false

        enum class Start { NONE, KEEP, DROP }

        /** The window resized in [field]; [composing]: there is code the engine holds for it. */
        fun resized(field: Any?, composing: Boolean, now: Long) {
            this.field = field.takeIf { composing }
            until = now + withinMs
        }

        private fun armed(now: Long) = field != null && now <= until

        /** At a finish, the view's or the input's: true where the engine keeps its code (its focus out left out). */
        fun finishing(now: Long): Boolean = armed(now).also { held = it }

        /** At a start: the kept code stays for the same field ([Start.KEEP]), or goes now where a finish kept it ([Start.DROP]). */
        fun started(field: Any?, now: Long): Start {
            if (armed(now) && field == this.field) {
                held = false
                return Start.KEEP
            }
            val drop = held
            this.field = null
            held = false
            return if (drop) Start.DROP else Start.NONE
        }
    }
}
