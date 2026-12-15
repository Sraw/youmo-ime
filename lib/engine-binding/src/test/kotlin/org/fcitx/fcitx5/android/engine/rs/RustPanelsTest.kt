/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import kotlin.random.Random
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.host.QuickPhraseFiles
import org.fcitx.fcitx5.android.host.QuickPhraseMine
import org.fcitx.fcitx5.android.host.QuickPhraseStore
import org.fcitx.fcitx5.android.input.address.AddressBook
import org.fcitx.fcitx5.android.input.address.AddressField
import org.fcitx.fcitx5.android.input.address.AddressLearning
import org.fcitx.fcitx5.android.input.address.AddressLists
import org.fcitx.fcitx5.android.input.address.AddressSuggestions
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunks
import org.fcitx.fcitx5.android.input.clipboard.ClipboardExcerpt
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPage
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPages
import org.fcitx.fcitx5.android.input.clipboard.ClipboardSearch
import org.fcitx.fcitx5.android.input.clipboard.SwipePick
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** panel_door.rs's doors beside Kotlin's classes, the oracle; the rules themselves are held by ime-eval's golden files. */
class RustPanelsTest {
    private val random = Random(23)

    private fun one() = random.nextBoolean()

    private fun <T> few(of: List<T>): T? = if (random.nextInt(3) == 0) null else of.random(random)

    private fun text(most: Int = 8) = buildString { repeat(random.nextInt(most)) { append(PIECES.random(random)) } }

    @Test
    fun theClipboardsPagesAreKotlins() = repeat(RUNS) {
        val (page, back) = ClipboardPage.entries.random(random) to few(ClipboardPage.entries)
        val (a, b, c) = Triple(one(), one(), one())
        val (at, copies) = random.nextLong(4) to random.nextLong(4)
        assertEquals(ClipboardPages.opening(page, at, copies, a, back), RustClipboardPages.opening(page, at, copies, a, back))
        assertEquals(ClipboardPages.shows(page, a, b), RustClipboardPages.shows(page, a, b))
        assertEquals(ClipboardPages.favoritesEmpty(a, copies.toInt()), RustClipboardPages.favoritesEmpty(a, copies.toInt()))
        assertEquals(ClipboardPages.returnsAfterPaste(a, b), RustClipboardPages.returnsAfterPaste(a, b))
        assertEquals(ClipboardPages.unfavorited(a, b), RustClipboardPages.unfavorited(a, b))
        val menu = ClipboardPages.actions(page, a, b, c)
        assertEquals(menu to menu.filter { it in ClipboardPages.A11Y_ACTIONS }, RustClipboardPages.actions(page, a, b, c))
        val (recent, favorites) = List(2) { List(random.nextInt(6)) { "abc"[random.nextInt(3)].toString() to (random.nextInt(4) == 0) } }
        assertEquals(
            ClipboardPages.searched(page, a, recent, favorites, { it.second }) { it.first },
            RustClipboardPages.searched(page, a, recent, favorites, { it.second }) { it.first },
        )
        val entry = List(random.nextInt(7)) { "字x👍".repeat(random.nextInt(60)) }.joinToString("\n")
        assertEquals(ClipboardExcerpt.of(entry, b), RustClipboardPages.excerpt(entry, b))
    }

    @Test
    fun theEnterKeyAndTheQuickListAreRusts() {
        // (locked, 粘贴后返回) to ⏎ shown, and why
        for ((case, shown) in listOf(
            // locked: the panel stays, so a paste's line can be ended there
            (true to true) to true,
            (true to false) to true,
            // 粘贴后返回 on: back on the keys after a paste, whose own Return ends the line
            (false to true) to false,
            (false to false) to true,
        )) assertEquals("$case", shown, RustClipboardPages.showsEnter(case.first, case.second))
        assertEquals(true, RustQuickList.opens(list = true, entered = true, typedEmpty = true))
        assertEquals(false, RustQuickList.opens(list = false, entered = true, typedEmpty = true))
        assertEquals(false, RustQuickList.opens(list = true, entered = true, typedEmpty = false))
        assertEquals(false, RustQuickList.closes(quick = true, typedEmpty = true))
        assertEquals(true, RustQuickList.closes(quick = false, typedEmpty = true))
        assertEquals(true, RustQuickList.closes(quick = true, typedEmpty = false))
    }

    @Test
    fun itsPiecesAreKotlins() = repeat(RUNS) {
        val text = text(14)
        val runs = ClipboardChunks.hanRuns(text)
        assertEquals(runs, RustClipboardChunks.hanRuns(text))
        // some runs the model did not answer
        val words = runs.filter { one() }.associateWith { run -> (listOf(0, run.length) + (1 until run.length).filter { !run[it].isLowSurrogate() && one() }).distinct().sorted().toIntArray() }
        val all = ClipboardChunks.chunks(text, words)
        assertEquals(all, RustClipboardChunks.chunks(text, words))
        val max = random.nextInt(text.length + 3)
        assertEquals("$text to $max", ClipboardChunks.cut(text, max), RustClipboardChunks.cut(text, max))
        if (all.isEmpty()) return@repeat
        val picked = all.filter { one() }.let { if (one()) it else it.shuffled(random) }
        assertEquals(ClipboardChunks.join(text, all, picked), RustClipboardChunks.join(text, all, picked))
        val anchor = random.nextInt(all.size)
        val (kotlin, rust) = SwipePick(all, picked, anchor) to RustSwipePick(all, picked, anchor)
        repeat(5) { random.nextInt(-2, all.size + 2).let { assertEquals(kotlin.to(it), rust.to(it)) } }
    }

    @Test
    fun aSweepOverThemIsKotlins() = repeat(RUNS * 2) {
        val (x, y) = random.nextInt(-40, 41) / 2f to random.nextInt(-40, 41) / 2f
        assertEquals(SwipePick.startsSwipe(x, y, 8f), RustSwipePick.startsSwipe(x, y, 8f))
        val (at, least, most) = Triple(random.nextInt(-10, 310).toFloat(), random.nextInt(300).toFloat(), random.nextInt(300).toFloat())
        assertEquals(SwipePick.scrollDirection(at, least, most, 300, 80, 16f), RustSwipePick.scrollDirection(at, least, most, 300, 80, 16f))
    }

    @Test
    fun itsSearchIsKotlins() {
        val readings = mapOf('你' to listOf("ni"), '好' to listOf("hao"), '女' to listOf("nv", "ru"), '略' to listOf("lve"), '长' to listOf("chang", "zhang"), '公' to listOf("gong"), '园' to listOf("yuan"))
            .map { (c, r) -> c.code to r.map(Syllables::id).toIntArray() }.toMap()
        val (kotlin, rust) = ClipboardSearch.of(readings) to RustClipboardSearch(readings)
        var found = 0
        repeat(RUNS * 2) {
            val entries = List(6) { text() }
            val query = listOf("n", "nh", "nihao", "lue", "lve", "zh", "chang", "gyuan", "gy", "a", "AB", "1", "", "g y").random(random)
            assertEquals(ClipboardSearch.letters(query), RustClipboardSearch.letters(query))
            val limit = random.nextInt(1, 7)
            val hits = kotlin.search(entries, query, limit) { it }
            assertEquals(query, hits, rust.search(entries, query, limit) { it })
            found += hits.size
            for ((text, at) in hits) assertEquals(ClipboardSearch.excerpt(text, at), RustClipboardSearch.excerpt(text, at))
        }
        assertTrue(found > 0)
        // matches far into a long text, round a surrogate pair at either end
        for (before in 0..20) for (after in listOf(0, 1, 70, 78, 79, 80, 81, 200)) {
            val text = "👍".repeat(before) + (if (one()) "x" else "") + "你好" + "👍".repeat(after / 2) + "\n".repeat(after % 2)
            val at = kotlin.find(text, "nihao")!!
            assertEquals(ClipboardSearch.excerpt(text, at), RustClipboardSearch.excerpt(text, at))
        }
    }

    @Test
    fun theAddressBookIsKotlins() = repeat(RUNS / 2) {
        val (email, url) = listOf("qq.com\n@QQ.com\nbad\n163.com", AddressLists.serialize(AddressLists.DEFAULT_EMAIL), "").random(random) to listOf(".com\ncn\n.com.cn", "").random(random)
        val lists = AddressLists(AddressLists.parse(email, AddressLists::emailEntry), AddressLists.parse(url, AddressLists::urlEntry))
        val read = RustAddressLists(email, url)
        assertEquals(lists.email to lists.url, read.email to read.url)
        var kotlin = AddressBook.parse("2\t@qq.com\nx\n3\t.com\n1\t@gone.com", "2\tme@qq.com\n1\tME@qq.com\n0\ta@b.c\n5\tyou@163.com")
        var rust = RustAddressBook.parse("2\t@qq.com\nx\n3\t.com\n1\t@gone.com", "2\tme@qq.com\n1\tME@qq.com\n0\ta@b.c\n5\tyou@163.com")
        repeat(8) {
            fun same() = assertEquals(listOf(kotlin.serializeCounts(), kotlin.serializeAddresses(), kotlin.addresses), listOf(rust.countsText, rust.addressesText, rust.addresses))
            same()
            val (text, started, remember) = Triple(ADDRESSED.random(random), ADDRESSED.random(random), one())
            val field = AddressField.entries.random(random)
            when (random.nextInt(6)) {
                0 -> kotlin = kotlin.forget("Me@qq.com").also { rust = rust.forget("Me@qq.com") }
                1 -> kotlin = kotlin.forgetAddresses().also { rust = rust.forgetAddresses() }
                2 -> kotlin = kotlin.merged(AddressBook.parse("9\t.com", "7\tyou@163.com\n1\tnew@qq.com")).also { rust = rust.merged(RustAddressBook.parse("9\t.com", "7\tyou@163.com\n1\tnew@qq.com")) }
                else -> kotlin = kotlin.left(field, text, lists, remember, started).also { rust = rust.left(AddressLearning.Left(field, text, started), read, remember) }
            }
            same()
            // saved and read again, as the store has it
            kotlin = AddressBook.parse(kotlin.serializeCounts(), kotlin.serializeAddresses())
            rust = RustAddressBook.parse(rust.countsText, rust.addressesText)
            val suggestions = RustAddressSuggestions(read, rust)
            val (before, after) = ADDRESSED.random(random) to listOf("", "", "@qq.com", "/x", " b").random(random)
            val (habits, remembers, most) = Triple(one(), one(), listOf(256, 5).random(random))
            val book = kotlin.takeIf { habits }?.let { if (remembers) it else AddressBook(it.counts) }
            assertEquals("$field $before|$after", AddressSuggestions.suggest(field, before, after, lists, book, most), suggestions.suggest(field, before, after, habits, remembers, most))
        }
        for (typed in listOf("@QQ.com", " com", ".CN", "a b", "", ".", "例子.中国")) {
            assertEquals(AddressLists.emailEntry(typed) to AddressLists.urlEntry(typed), RustAddressLists.emailEntry(typed) to RustAddressLists.urlEntry(typed))
        }
    }

    @Test
    fun whenAnAddressIsLearnedIsKotlins() = repeat(RUNS / 2) {
        val (kotlin, rust) = AddressLearning() to RustAddressLearning()
        var cleared = 0
        repeat(24) {
            if (random.nextInt(8) == 0) cleared++
            val (name, field, text) = Triple(listOf("a", "b").random(random), few(AddressField.entries), few(listOf("", "me@qq.com", "x")))
            val (learns, read) = (random.nextInt(4) != 0) to (random.nextInt(4) != 0)
            when (random.nextInt(8)) {
                0, 1, 2 -> assertEquals(kotlin.start(name, field, learns, text, read, cleared), rust.start(name, field, learns, text, read, cleared))
                3 -> assertEquals(kotlin.end(cleared), rust.end(cleared))
                else -> kotlin.seen(text, read).also { rust.seen(text, read) }
            }
        }
    }

    @Suppress("CyclomaticComplexMethod")
    @Test
    fun theQuickPhrasesAreKotlins() = repeat(RUNS / 4) {
        var (mine, used) = MINE.toByteArray() as ByteArray? to null as String?
        if (random.nextInt(8) == 0) mine = null
        val removed = ArrayList<QuickPhraseStore.Removed>()
        repeat(16) { step ->
            val kotlin = QuickPhraseStore(mine?.let(QuickPhraseFiles::readMine) ?: QuickPhraseMine.EMPTY, used?.let(QuickPhraseFiles::parseUsed).orEmpty())
            val rust = RustQuickPhrases(mine, used)
            val entry = kotlin.mine.entries.randomOrNull(random) ?: QuickPhraseEntry("k", "c")
            val (new, at) = QuickPhraseEntry(listOf("wz", "K", "a1").random(random), listOf("百度\n二", "x\\y", "👍").random(random), listOf("", "注").random(random), listOf("", "工作").random(random)) to 1000L + step
            val (folder, to) = listOf("工作", "家", "新").random(random) to listOf("家", "旧").random(random)
            var (said, told) = null as QuickPhraseStore? to null as RustQuickPhrases.Write?
            var both = true
            when (random.nextInt(8)) {
                0, 1 -> few(listOf(entry)).let { old -> said = kotlin.put(old, new, at).also { told = rust.put(old, new, at) } }
                2 -> {
                    val (k, r) = kotlin.remove(entry) to rust.remove(entry)
                    assertEquals(k?.second?.let { Triple(it.entry, it.index, it.usedAt) }, r?.second?.let { Triple(it.entry, it.index, it.usedAt) })
                    k?.second?.let(removed::add)
                    said = k?.first.also { told = r?.first }
                }
                3 -> removed.randomOrNull(random)?.let { said = kotlin.restore(it).also { _ -> told = rust.restore(it) } }
                4 -> {
                    both = false
                    val of = listOf(entry.copy(folder = "x"), new).random(random)
                    said = kotlin.used(of, at).also { told = rust.used(of, at) }
                }
                5 -> said = kotlin.addFolder(folder).also { told = rust.addFolder(folder) }
                6 -> said = kotlin.renameFolder(folder, to).also { told = rust.renameFolder(folder, to) }
                else -> if (one()) {
                    val (k, r) = kotlin.deleteFolder(folder) to rust.deleteFolder(folder)
                    assertEquals(k?.second, r?.second)
                    said = k?.first.also { told = r?.first }
                } else {
                    val bytes = listOf("a b\n中文 键\nwz 百度\n".toByteArray(), "x ".toByteArray() + "汉字".toByteArray(charset("GBK")), ByteArray(0)).random(random)
                    val (k, r) = kotlin.import(bytes) to rust.import(bytes)
                    assertEquals(k.second, r.second)
                    said = k.first.also { told = r.first }
                }
            }
            assertEquals(said?.let { (if (both) it.mineText() else null) to it.usedText() }, told?.let { it.mine to it.used })
            told?.let { w ->
                w.mine?.let { mine = it.toByteArray() }
                used = w.used
            }
        }
    }

    private companion object {
        const val RUNS = 400
        val PIECES = listOf("你", "好", "女", "略", "长", "公园", "ab", "A", "n", " ", "\n", "12", "，", "👍", "👨‍👩‍👧", "🇨🇳", "é", "https://a.b/c).", "me@qq.com", "​", "略")
        val ADDRESSED = listOf("", ".com", "me", "m", "me@", "me@q", "me@qq.com", "a+b@163.com，you@163.com", "baidu", "baidu.c", "https://", "https://sina.com.c", "www.x.com.cn/p", "张三", "you@163.com", "me@qq.com me@qq.com")
        const val MINE = "wz 百度\nk 一二三\n#n｜注 内容\n"
    }
}
