/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The user's quick phrases: files, order, matching keys. */
class QuickPhraseBookTest {

    private val gh = QuickPhraseEntry("gh", "https://github.com/Sraw/youmo-ime")
    private val addr = QuickPhraseEntry("addr", "北京市海淀区\n3 号楼 502")
    private val hi = QuickPhraseEntry("Hi", "你好")

    private fun keys(s: String) = s.map { setOf(it.code) }

    // Notepad's BOM is no part of a key; the same key in another case is the same entry
    @Test
    fun mineFileDropsABomTooLongContentAndCaseOnlyDuplicates() {
        val bom = byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte())
        val long = QuickPhraseEntry("long", "x".repeat(QuickPhraseBook.MAX_CONTENT + 1))
        val text = QuickPhraseFiles.formatMine(listOf(gh, hi, hi.copy(key = "HI"), long, addr)).toByteArray()
        assertEquals(listOf(gh, hi, addr), QuickPhraseFiles.parseMine(bom + text))
        assertEquals("gh", QuickPhraseFiles.parse(bom + text).entries.first().key)
        assertEquals(5, QuickPhraseFiles.parse(text).entries.size)
        assertTrue(hi.sameAs(hi.copy(key = "hI")))
        assertFalse(hi.sameAs(hi.copy(content = "您好")))
        // the book of such a file lists the first alone
        assertEquals(listOf(hi), QuickPhraseBook(QuickPhraseTable.EMPTY, listOf(hi, hi.copy(key = "HI"))).mine)
    }
}
