/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PageCleanerTest {

    /** Ten sentences of 25 Han characters no other page has: 250, all different. */
    private fun article(page: Int) = (0 until 10).map { line ->
        (0 until 25).map { '一' + page * 400 + line * 30 + it }.joinToString("") + "。"
    }

    private val footer = "版权所有，转载请注明出处。"
    private val menu = "首页 新闻 关于我们"

    @Test
    fun aLineOnManyPagesAndAMenuAreTakenOut() {
        val cleaner = PageCleaner(sketchBits = 12, minRepeats = 3)
        val pages = (0 until 3).map { (listOf(menu) + article(it) + footer).joinToString("\n") }
        pages.forEach(cleaner::count)
        // the footer on all three pages; the menu, no sentence end and short, on any
        assertEquals(article(0).joinToString("\n"), cleaner.clean(pages[0]))
        // counted on two pages only, the footer stays: under three; an indent and blank lines go
        val fresh = PageCleaner(sketchBits = 12, minRepeats = 3)
        pages.take(2).forEach(fresh::count)
        assertEquals((article(0) + footer).joinToString("\n"), fresh.clean("  " + pages[0].replace(menu + "\n", "") + "\n\n"))
    }

    @Test
    fun aShortPageSpamAndTheSameCharactersOverAndOverAreLeftOut() {
        val cleaner = PageCleaner(sketchBits = 12)
        // 175 Han characters left: under 200
        assertNull(cleaner.clean(article(1).take(7).joinToString("\n")))
        // a spam word of two in each sentence: 10 in 270 Han characters, over 3 a thousand
        val spam = article(2).mapIndexed { i, line -> line.dropLast(3) + (if (i % 2 == 0) "在线观看" else "免费观看") + "。" }
        assertNull(cleaner.clean(spam.joinToString("\n")))
        // 3 in 1006 is not
        val some = (2..5).flatMap(::article).mapIndexed { i, line ->
            if (i < 3) line.dropLast(3) + (if (i == 0) "在线观看" else "免费观看") + "。" else line
        }
        assertEquals(some.joinToString("\n"), cleaner.clean(some.joinToString("\n")))
        // 300 Han characters of 2 different ones and a full stop
        assertNull(cleaner.clean("哈嘿".repeat(150) + "。"))
    }

    @Test
    fun aSpamWordCountsOnlyWholeAndBesideAnother() {
        val cleaner = PageCleaner(sketchBits = 12)
        // 30 av in 250 Han characters, every one inside have, Java or JAVA
        val english = article(3).map { "$it have Java JAVA" }
        assertEquals(english.joinToString("\n"), cleaner.clean(english.joinToString("\n")))
        // an everyday word alone, however often, is what the page is about
        val asia = article(4).map { it.dropLast(3) + "亚洲。" }
        assertEquals(asia.joinToString("\n"), cleaner.clean(asia.joinToString("\n")))
        // AV standing alone counts, beside another word
        val adult = article(5).mapIndexed { i, line -> line.dropLast(3) + (if (i % 2 == 0) "AV" else "无码") + "。" }
        assertNull(cleaner.clean(adult.joinToString("\n")))
    }

    @Test
    fun aWordOnlySpamSaysIsEnoughAloneAndOneWordWrittenTwoWaysIsOne() {
        val cleaner = PageCleaner(sketchBits = 12)
        // what only a page selling it repeats
        val selling = article(6).map { it.dropLast(3) + "约炮。" }
        assertNull(cleaner.clean(selling.joinToString("\n")))
        // regions said together, as 欧美日韩 often are, are one word: what the page is about
        val regions = article(7).mapIndexed { i, line -> line.dropLast(3) + (if (i % 2 == 0) "欧美" else "日韩") + "。" }
        assertEquals(regions.joinToString("\n"), cleaner.clean(regions.joinToString("\n")))
        // nor are av and AV two
        val cased = article(8).mapIndexed { i, line -> "$line ${if (i % 2 == 0) "av" else "AV"}" }
        assertEquals(cased.joinToString("\n"), cleaner.clean(cased.joinToString("\n")))
        // a region beside another everyday word is spam
        val listing = article(9).mapIndexed { i, line -> line.dropLast(3) + (if (i % 2 == 0) "日韩" else "自拍") + "。" }
        assertNull(cleaner.clean(listing.joinToString("\n")))
    }

    @Test
    fun aLongPageIsHeldToTheVarietyOfOneOf2000() {
        val cleaner = PageCleaner(sketchBits = 12)
        // a thousand different sentences of 2000 different characters: under one in ten, as long articles are
        val long = (0 until 1000).joinToString("\n") { i -> (0 until 25).map { '一' + (i * 26 + it) % 2000 }.joinToString("") + "。" }
        assertEquals(long, cleaner.clean(long))
        // two over and over is left out however long
        assertNull(cleaner.clean("哈嘿".repeat(5000) + "。"))
    }

    /** Pages [first] to [last] with [words], one ending each of the first sentences. */
    private fun saying(first: Int, last: Int, vararg words: String) = (first..last).flatMap(::article)
        .mapIndexed { i, line -> words.getOrNull(i)?.let { line.dropLast(it.length + 1) + it + "。" } ?: line }.joinToString("\n")

    @Test
    fun aPageOfPornGamblingOrDrugSellingGoesThoughItsWordsAreFew() {
        val cleaner = PageCleaner(sketchBits = 12)
        // two words in 750 Han characters: under the old 3 a thousand
        for (sold in listOf(arrayOf("蜜穴", "抽插"), arrayOf("约炮", "人妻"), arrayOf("乐鱼", "体育官网"), arrayOf("百家樂", "博彩"), arrayOf("催情水", "持久液"))) {
            val page = saying(10, 12, *sold)
            assertNull(sold.joinToString(), cleaner.clean(page))
        }
        // one of them alone, three times
        assertNull(cleaner.clean(saying(10, 12, "娛樂城", "娛樂城", "娛樂城")))
        // a long novel with three words in 5000
        assertNull(cleaner.clean(saying(10, 29, "潮吹", "小穴", "抽插")))
    }

    @Test
    fun newsLawHealthAndThePagesAgainstThemStay() {
        val cleaner = PageCleaner(sketchBits = 12)
        for (told in listOf(
            arrayOf("色情", "赌博", "赌场", "卖淫嫖娼"), arrayOf("冰毒", "海洛因", "禁毒", "缉毒"), arrayOf("自慰", "内射", "人妻", "自慰"),
            // an everyday word's part: 国内射击, 人口爆炸, 韦德 the player
            arrayOf("国内射击", "人口爆炸", "韦德", "博彩"), arrayOf("威而钢", "催情", "持久液"), arrayOf("裸聊"),
        )) {
            val page = saying(36, 39, *told)
            assertEquals(told.joinToString(), page, cleaner.clean(page))
        }
        // the police telling of it, and the same page without them
        val told = saying(36, 39, "博彩", "百家乐", "警方", "判处")
        assertEquals(told, cleaner.clean(told))
        assertNull(cleaner.clean(told.replace("警方", "大家").replace("判处", "都说")))
    }

    @Test
    fun aWordInsideAnEverydayOneIsNotCounted() {
        val cleaner = PageCleaner(sketchBits = 12)
        // each word three times, which its own page does not survive
        for ((inside, alone) in listOf(
            "曹操逼迫" to "操逼", "体操逼近" to "操逼", "青草逼近" to "草逼", "小穴位" to "小穴", "小鸡八只" to "鸡八", "牛乳交易" to "乳交", "水乳交融" to "乳交", "去吃鸡吧" to "鸡吧", "巨乳症" to "巨乳",
            "浪潮吹来" to "潮吹", "音乐竞赛" to "乐竞", "快乐竞猜" to "乐竞", "快乐鱼" to "乐鱼", "北京28日电" to "北京28", "北京2800" to "北京28",
            "中华体会" to "华体会", "清华体会" to "华体会", "米兰体育场" to "米兰体育", "皇冠体育馆" to "皇冠体育", "开云官方宣布" to "开云官方",
            "雷公藤素" to "藤素", "黄藤素" to "藤素",
        )) {
            val page = saying(36, 39, inside, inside, inside)
            assertEquals(inside, page, cleaner.clean(page))
            // alone it costs the page, or its line
            val said = saying(36, 39, "$alone，$alone，$alone")
            assertNotEquals(alone, said, cleaner.clean(said))
        }
    }

    @Test
    fun thePolicesWarningOfNudeChatsAndPornSitesStays() {
        val cleaner = PageCleaner(sketchBits = 12)
        for (told in listOf(arrayOf("裸聊", "裸聊", "裸聊", "反诈", "民警"), arrayOf("成人网站", "裸聊", "约炮", "警方", "嫌疑人"))) {
            val page = saying(36, 39, *told)
            assertEquals(told.joinToString(), page, cleaner.clean(page))
            assertNull(cleaner.clean(saying(36, 39, *told.take(3).toTypedArray())))
        }
    }

    @Test
    fun aLineWithAnObsceneWordIsLeftOutOfAPageThatStays() {
        val cleaner = PageCleaner(sketchBits = 12)
        val page = article(34) + article(35)
        val said = page.toMutableList().apply { add(5, "这句话里有个操逼的词。") }
        assertEquals(page.joinToString("\n"), cleaner.clean(said.joinToString("\n")))
        val near = page + "春节日益逼近，生日逼近，懵逼的人说牛逼。" + "曹操逼迫百官，野草逼近。"
        assertEquals(near.joinToString("\n"), cleaner.clean(near.joinToString("\n")))
    }

    @Test
    fun aPageIsJudgedWithItsObsceneLines() {
        val cleaner = PageCleaner(sketchBits = 12)
        // three words in 750 Han characters, each on a line of its own
        assertNull(cleaner.clean(saying(10, 12, "操逼", "鸡巴", "淫水")))
    }

    @Test
    fun theHashIsFnv1a() {
        // the published FNV-1a test vector for "a", 0xaf63dc4c8601ec8c, over chars rather than bytes: one and the same for ASCII
        assertEquals(-0x509c23b379fe1374L, PageCleaner.hash("a"))
    }
}
