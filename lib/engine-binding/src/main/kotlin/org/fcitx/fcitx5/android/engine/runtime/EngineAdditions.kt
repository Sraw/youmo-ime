/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.user.DictionaryCompiler

/**
 * What the user added to pinyin: custom phrases and enabled dictionaries, read only when the user's words are made.
 * [dictionaries] identifies them so a reload rereads only on change; keyboard edits to phrases go to [savePhrases].
 */
class EngineAdditions(
    val phrases: String,
    val dictionaries: String,
    val savePhrases: (CustomPhrases) -> Unit = {},
    /**
     * Enabled dictionaries merged with the base and compiled (null for none): asked once per additions.
     * @throws java.io.IOException if it cannot be opened: typing goes on without it, told once
     */
    val dictionary: () -> DictionaryCompiler.Compiled?,
    /** Compiled against another base (recompile pending): its words the base now has are left to the base till then. */
    val dictionaryStale: Boolean = false,
    /** Some enabled dictionaries are not in [dictionary] yet, so a removed word is not known to be none of theirs and forgets no learning. */
    val dictionaryPending: () -> Boolean = { false },
    /** The common words as read ([CommonWords.format]); keyboard deletions go out as [savePhrases]. */
    val commonWords: String = "",
    val saveCommonWords: (CommonWords) -> Unit = {},
    /** 生僻字屏蔽 as read ([org.fcitx.fcitx5.android.engine.user.RareChoice.format]); empty for off. */
    val rareChars: String = "",
)
