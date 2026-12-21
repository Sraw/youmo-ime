/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import org.junit.Assert.assertEquals
import org.junit.Test

class EnglishTextTest {

    private fun runs(text: String): List<String> {
        val out = ArrayList<String>()
        EnglishText.runs(text) { words, sentence -> out += (if (sentence) "^" else "") + words.joinToString(" ") }
        return out
    }

    private fun rows(vararg rows: Pair<String, () -> Unit>) {
        val failed = rows.mapNotNull { (name, check) -> runCatching(check).exceptionOrNull()?.let { name to it } }
        // a row that throws says what and where: its class, and the first one's stack as the cause
        if (failed.isNotEmpty()) {
            throw AssertionError(failed.joinToString("\n") { (name, e) -> "$name: ${e::class.simpleName}: ${e.message}" }, failed[0].second)
        }
    }

    // contract: lib/engine-rs/core/src/english/text.rs, the engine's copy of this split, holds these rows too: change both
    @Test
    fun textIsReadAsRunsOfWords() = rows(
        "sentences are runs that start one" to {
            assertEquals(listOf("^Hello there", "^How are you", "^Fine"), runs("Hello there. How are you?\nFine"))
        },
        // any Unicode space separates words; U+2028, U+2029 and U+0085 break lines as \n does
        "unicode spaces separate and unicode line breaks end a sentence" to {
            assertEquals(listOf("^Hi there", "^Fine", "^Ok", "^Yes"), runs("Hi\u00A0there.\u2003Fine\u2028Ok\u2029Yes"))
            assertEquals(listOf("^Hi", "^Yes", "^Ok"), runs("Hi\u000BYes\u000COk"))
        },
        "commas quotes and dashes keep a run going" to {
            assertEquals(listOf("^Well I said yes and no"), runs("Well, I said \"yes\" - and (no)"))
        },
        // the curly apostrophe as the straight one; quotes round a word are none of it
        "an apostrophe between letters is the words" to {
            assertEquals(listOf("^I don't know it's John's"), runs("I don’t know 'it's' John's"))
        },
        "a number a symbol or a letter past ASCII breaks the run starting no sentence" to {
            assertEquals(listOf("^I have", "cats and", "dogs", "is here"), runs("I have 3 cats and & dogs café is here"))
        },
        "an abbreviation or an initial ends no sentence" to {
            assertEquals(listOf("^Mr Smith met J Doe", "^Then"), runs("Mr. Smith met J. Doe. Then"))
        },
        // the word after them was read inside a sentence: its capital a name's, corrected only for a key beside
        "no etc. and I end a sentence" to {
            assertEquals(listOf("^I said no", "^Then so do I", "^Pens etc", "^Last"), runs("I said no. Then so do I. Pens etc. Last"))
            assertEquals(listOf("^No", "is here"), runs("No. 5 is here"))
        },
        "a full stop inside a word spoils it" to {
            assertEquals(listOf("^see", "for more"), runs("see example.com for more"))
        },
        "a word too long is none" to {
            assertEquals(listOf("^a", "b"), runs("a ${"x".repeat(EnglishText.MAX_WORD + 1)} b"))
        },
    )
}
