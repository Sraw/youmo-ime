/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.engine.rs.ffi.RsPhrase
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhraseKeyTyped
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhraseOrderTyped
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhrasesFormat
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhrasesImported
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhrasesMerged
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhrasesRead
import org.fcitx.fcitx5.android.engine.rs.wellFormed
import org.fcitx.fcitx5.android.engine.user.dictionaryCall

/** 自定义短语's file, read and written by the engine's rules. */
class CustomPhrases private constructor(val all: List<Phrase>) {

    /** [order] among its key's, negative while turned off. */
    data class Phrase(val key: String, val order: Int, val value: String)

    /** A file's phrases to go after the list, how many more had no room, and the [most] a list holds. */
    class Imported(val added: List<Phrase>, val over: Int, val most: Int)

    companion object {
        fun parse(text: String) = CustomPhrases(dictionaryCall { customPhrasesRead(text) }.map(::phrase))

        fun format(phrases: List<Phrase>): String =
            dictionaryCall { customPhrasesFormat(phrases.map(::told)) }

        /** Those of [text], a file, that [list] has not yet, on or off alike. */
        fun imported(list: List<Phrase>, text: String): Imported =
            dictionaryCall { customPhrasesImported(list.map(::told), text.wellFormed()) }.run { Imported(added.map(::phrase), over, most) }

        /** What of [typed] in 输入码 is kept: letters alone, lower case. */
        fun keyTyped(typed: String): String = dictionaryCall { customPhraseKeyTyped(typed.wellFormed()) }

        /** 1 for no number, and for 0: neither on nor off, it would vanish. */
        fun orderTyped(typed: String): Int = dictionaryCall { customPhraseOrderTyped(typed.wellFormed()) }

        private fun phrase(p: RsPhrase) = Phrase(p.key, p.order, p.value)

        private fun told(p: Phrase) = RsPhrase(p.key.wellFormed(), p.order, p.value.wellFormed())

        /** [mine]'s changes since [base] over the file as it is now, [theirs]; all the file's text. */
        fun merged(base: String, mine: String, theirs: String): String = dictionaryCall { customPhrasesMerged(base, mine, theirs) }
    }
}
