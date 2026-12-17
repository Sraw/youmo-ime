/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class ReadersTest {

    private fun arpa(text: String, sink: ArpaReader.Sink = ArpaReader.Sink { _, _, _ -> }) =
        ArpaReader.read(text.trimIndent().reader().buffered(), "lm", sink)

    private fun assertSourceError(line: Int, reason: String, block: () -> Unit) {
        try {
            block()
            fail("accepted")
        } catch (e: SourceException) {
            assertEquals(e.message, line, e.line)
            assertTrue(e.message, e.message!!.contains(reason))
        }
    }

    @Test
    fun fieldsSplitOnAnyRunOfWhitespace() {
        assertEquals(listOf("你好", "ni'hao", "0"), " 你好\t ni'hao  0\t\r".fields())
        assertEquals(listOf("a", "\u3000"), "a \u3000".fields())
        assertEquals(emptyList<String>(), " \t ".fields())
    }

    @Test
    fun arpaNgramsArriveWithTheirBackoffs() {
        val got = ArrayList<String>()
        val counts = arpa(TINY_ARPA) { words, prob, backoff -> got += "${words.joinToString(" ")} $prob $backoff" }
        assertEquals(listOf(3, 1, 1), counts)
        assertEquals(listOf("<unk> -5.0 0.0", "你 -1.0 -0.5", "好 -1.5 0.0", "你 好 -0.3 -0.1", "你 好 你 -0.7 0.0"), got)
    }

    @Test
    fun arpaStructureIsChecked() {
        assertSourceError(0, "declares 2 1-grams, the file has 3") { arpa(TINY_ARPA.replace("ngram 1=3", "ngram 1=2")) }
        assertSourceError(0, "truncated") { arpa(TINY_ARPA.replace("\\end\\", "")) }
        // a preamble before \data\ is skipped, as SRILM and KenLM do
        assertEquals(listOf(3, 1, 1), arpa("# made by a toolkit\n" + TINY_ARPA.trimIndent()))
        assertSourceError(5, "only up to 3-grams") { arpa(TINY_ARPA.replace("ngram 3=1", "ngram 3=1\nngram 4=1")) }
        assertSourceError(15, "expected a 3-gram") { arpa(TINY_ARPA.replace("-0.7\t你 好 你", "-0.7\t你 好 你\t-0.2")) }
        assertSourceError(8, "bad probability") { arpa(TINY_ARPA.replace("-1.0\t你", "x\t你")) }
    }

    companion object {
        const val TINY_ARPA = """
            \data\
            ngram 1=3
            ngram 2=1
            ngram 3=1

            \1-grams:
            -5.0	<unk>
            -1.0	你	-0.5
            -1.5	好

            \2-grams:
            -0.3	你 好	-0.1

            \3-grams:
            -0.7	你 好 你

            \end\
        """
    }
}
