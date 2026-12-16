/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/** 语音先问再记, followed by the engine: what it asks and answers. */
object VoiceEdits {
    /**
     * [replaces]: this window's earlier prompt at the same place, removed as this one goes in. [hint]: the once-only
     * 「把整个词删掉重打，语音才能记住」. [always]: 「以后总是换」, where the word model would not put it in; [added]: the word was
     * added already, so taking it back leaves it so.
     */
    class Ask(
        val word: String,
        val pinyin: String,
        val heard: String,
        val replaces: String?,
        val hint: Boolean,
        val cells: Set<Int> = emptySet(),
        val always: Boolean = false,
        val added: Boolean = false,
    )

    /** Whether a window is still open, and what to ask once [confirm]ed. */
    class Reply(val open: Boolean, val ask: Ask?)
}
