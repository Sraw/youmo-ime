/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.Uat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** `mine.mb` and `mine.used` of version 2 (the Rust host's): notes, folders, the old files read. */
class QuickPhraseFilesTest {

    private val header = "#youmo-quickphrase-v2"

    private val baidu = QuickPhraseEntry("#wz", "www.baidu.com", "百度")
    private val sina = QuickPhraseEntry("#wz", "www.sina.com.cn", "新浪", folder = "网址")
    private val gh = QuickPhraseEntry("gh", "https://github.com", folder = "网址")
    private val home = QuickPhraseEntry("", "北京市海淀区\n3 号楼", "地址")

    // the owner's file of before: notes typed into keys, one key all Chinese
    private val v1 = "#wz百度 www.baidu.com\n#wz新浪 www.sina.com.cn\n地址 \"北京市海淀区\\n3 号楼\"\ngh https://github.com\n"

    @Test
    @Uat("QU-27")
    fun aFileOfBeforeHasItsKeysSplitFromTheFirstCharacterNotAsciiOnAndNoneLost() {
        val mine = QuickPhraseFiles.readMine(v1.toByteArray())
        assertEquals(
            listOf(baidu, QuickPhraseEntry("#wz", "www.sina.com.cn", "新浪"), home, QuickPhraseEntry("gh", "https://github.com")),
            mine.entries,
        )
        assertEquals(emptyList<String>(), mine.folders)
        assertEquals(listOf(home), mine.entries.filter { it.keyless })
        // the rule, and that version 1 keeps whatever follows as it is
        assertEquals(listOf(QuickPhraseEntry("a1-", "v", "中b")), QuickPhraseFiles.parseMine("a1-中b v\n".toByteArray()))
        assertEquals(listOf(QuickPhraseEntry("abc", "v")), QuickPhraseFiles.parseMine("abc v\n".toByteArray()))
        // one bar dropped, whichever version: a file of now a build before rewrote has no version line
        assertEquals("x", QuickPhraseFiles.parseMine("a｜x v\n".toByteArray()).single().note)
        assertEquals("｜x", QuickPhraseFiles.parseMine("a｜｜x v\n".toByteArray()).single().note)
        assertEquals("x y", QuickPhraseFiles.parseMine("a｜x\u00a0y v\n".toByteArray()).single().note)
        // an old key and content the same as another's but for its Chinese tail stays two entries
        val twins = "#wz百度 x\n#wz新浪 x\n"
        assertEquals(2, QuickPhraseFiles.parseMine(twins.toByteArray()).size)
    }

    @Test
    @Uat("QU-26", "QU-27")
    fun version2RoundTripsNotesFoldersEmptyFoldersAndKeylessOnes() {
        val spaced = QuickPhraseEntry("w", "x", "a b", folder = "工作 邮箱")
        val entries = listOf(baidu, sina, home, gh, spaced)
        val text = QuickPhraseFiles.formatMine(entries, listOf("网址", "空的"))
        assertEquals(
            header + "\n" +
                "#wz｜百度 www.baidu.com\n" +
                "｜地址 \"北京市海淀区\\n3 号楼\"\n" +
                "【目录】网址\n" +
                "#wz｜新浪 www.sina.com.cn\n" +
                "gh https://github.com\n" +
                "【目录】空的\n" +
                "【目录】工作 邮箱\n" +
                "w｜a b x\n",
            text,
        )
        val back = QuickPhraseFiles.readMine(text.toByteArray())
        assertEquals(listOf(baidu, home, sina, gh, spaced), back.entries)
        assertEquals(listOf("网址", "空的", "工作 邮箱"), back.folders)
        // written again as it was
        assertEquals(text, QuickPhraseFiles.formatMine(back.entries, back.folders))
    }

    @Test
    fun keysAreVisibleAsciiNotesAndFoldersOneLine() {
        assertTrue(QuickPhraseFiles.validKey("#wz"))
        assertTrue(QuickPhraseFiles.validKey("~".repeat(QuickPhraseBook.MAX_KEY)))
        assertFalse(QuickPhraseFiles.validKey("~".repeat(QuickPhraseBook.MAX_KEY + 1)))
        assertFalse(QuickPhraseFiles.validKey("wz百度"))
        assertFalse(QuickPhraseFiles.validKey("a b"))
        assertFalse(QuickPhraseFiles.validKey("😀"))
        assertTrue(QuickPhraseFiles.validNote("百度 首页"))
        assertFalse(QuickPhraseFiles.validNote("a\nb"))
        assertFalse(QuickPhraseFiles.validNote("a\tb"))
        assertFalse(QuickPhraseFiles.validNote(" a"))
        assertTrue(QuickPhraseFiles.validNote("长".repeat(QuickPhraseBook.MAX_NOTE)))
        assertFalse(QuickPhraseFiles.validNote("长".repeat(QuickPhraseBook.MAX_NOTE + 1)))
        for (shelf in listOf("全部", "未分类", "未分類", "All", "all", "ALL", "No folder", "no folder", "待补关键词", "待補關鍵詞", "Need a key", "need a key")) assertFalse(shelf, QuickPhraseFiles.validFolder(shelf))
        assertTrue(QuickPhraseFiles.validFolder("Allure"))
        assertFalse(QuickPhraseFiles.validFolder("a\u00a0b"))
        assertTrue(QuickPhraseFiles.validFolder("网址"))
        assertFalse(QuickPhraseFiles.validFolder(" 网址"))
        assertFalse(QuickPhraseFiles.validFolder(""))
        assertFalse(QuickPhraseFiles.validFolder("长".repeat(QuickPhraseBook.MAX_FOLDER + 1)))
        assertTrue(baidu.sameAs(baidu.copy(key = "#WZ", folder = "x")))
        assertFalse(baidu.sameAs(baidu.copy(note = "新浪")))
    }

    @Test
    @Uat("QU-26", "QU-27")
    fun version2ReadsCrLfLinesABomAndBarsOrFolderMarksInsideContent() {
        val bom = byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte())
        val crlf = header + "\r\n【目录】网址\r\n#wz｜百度 www.baidu.com\r\n"
        for (bytes in listOf(crlf.toByteArray(), bom + crlf.toByteArray())) {
            val read = QuickPhraseFiles.readMine(bytes)
            assertEquals(listOf("网址"), read.folders)
            assertEquals(listOf(baidu.copy(folder = "网址")), read.entries)
        }
        // a bar and a folder's mark in the content are the content's: written and read back as they were
        val inside = listOf(QuickPhraseEntry("a", "x｜y【目录】z", "注"), QuickPhraseEntry("b", "【目录】网址"), QuickPhraseEntry("c", "｜"))
        val text = QuickPhraseFiles.formatMine(inside)
        assertEquals(QuickPhraseMine(inside, emptyList()), QuickPhraseFiles.readMine(text.toByteArray()))
        // a folder line of a name that cannot be one (a shelf's): its entries in none
        val shelf = QuickPhraseFiles.readMine((header + "\n【目录】全部\nk v\n").toByteArray())
        assertEquals(QuickPhraseMine(listOf(QuickPhraseEntry("k", "v")), emptyList()), shelf)
    }

    // Notepad's BOM is no part of a key; the same key in another case is the same entry
    @Test
    fun mineFileDropsABomTooLongContentAndCaseOnlyDuplicates() {
        val gh = QuickPhraseEntry("gh", "https://github.com/Sraw/youmo-ime")
        val hi = QuickPhraseEntry("Hi", "你好")
        val addr = QuickPhraseEntry("addr", "北京市海淀区\n3 号楼 502")
        val bom = byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte())
        val long = QuickPhraseEntry("long", "x".repeat(QuickPhraseBook.MAX_CONTENT + 1))
        val text = QuickPhraseFiles.formatMine(listOf(gh, hi, hi.copy(key = "HI"), long, addr)).toByteArray()
        assertEquals(listOf(gh, hi, addr), QuickPhraseFiles.parseMine(bom + text))
        assertTrue(hi.sameAs(hi.copy(key = "hI")))
        assertFalse(hi.sameAs(hi.copy(content = "您好")))
        // the list of such a file has the first alone, the one used last first
        assertEquals(listOf(addr, hi), QuickPhraseFiles.ordered(listOf(hi, hi.copy(key = "HI"), addr), mapOf(addr to 5L)))
    }

    // pasted broken text: each check answers as for the rest of the text, and none throws
    @Test
    fun aLoneSurrogateIsNoKeysAndNoSpace() {
        val lone = "备\uD800注"
        assertFalse(QuickPhraseFiles.keyChars("a\uD800"))
        assertFalse(QuickPhraseFiles.validKey("a\uD800"))
        assertTrue(QuickPhraseFiles.validNote(lone))
        assertTrue(QuickPhraseFiles.validFolder(lone))
        assertFalse(QuickPhraseFiles.reservedFolder(lone))
        assertEquals("备\uFFFD注", QuickPhraseFiles.note(" $lone "))
    }
}
