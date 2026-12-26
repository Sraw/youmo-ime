/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.engine.rs.ffi.RsPhrase
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhrasesFormat
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhrasesMerged
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhrasesRead
import org.fcitx.fcitx5.android.engine.rs.wellFormed
import org.fcitx.fcitx5.android.engine.user.dictionaryCall

/** 自定义短语's file, read and written by the engine's rules. */
class CustomPhrases private constructor(val all: List<Phrase>) {

    /** [order] among its key's, negative while turned off. */
    data class Phrase(val key: String, val order: Int, val value: String)

    companion object {
        fun parse(text: String) = CustomPhrases(dictionaryCall { customPhrasesRead(text) }.map { Phrase(it.key, it.order, it.value) })

        fun format(phrases: List<Phrase>): String =
            dictionaryCall { customPhrasesFormat(phrases.map { RsPhrase(it.key.wellFormed(), it.order, it.value.wellFormed()) }) }

        /** [mine]'s changes since [base] over the file as it is now, [theirs]; all the file's text. */
        fun merged(base: String, mine: String, theirs: String): String = dictionaryCall { customPhrasesMerged(base, mine, theirs) }
    }
}
