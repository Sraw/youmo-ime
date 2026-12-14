/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

/**
 * The window changed size under the keyboard (folded, unfolded, turned, a resizable display): what becomes of each
 * piece of its state, as Rust's board/src/resized.rs says; whose `Kept` the service uses through RustResizeKept.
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
     * Anything more (the locale, the font scale) is the system's full restart.
     */
    fun only(diff: Int, size: Int, ignored: Int): Boolean = diff and size != 0 && diff and (size or ignored).inv() == 0
}
