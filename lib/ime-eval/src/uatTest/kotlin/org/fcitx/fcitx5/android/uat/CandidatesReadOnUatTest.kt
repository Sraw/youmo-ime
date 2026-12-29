/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/**
 * A list read on with no key (the bar scrolled, the panel opened, a page's next asked, a long press's look-alikes)
 * keeps what it showed where it showed it, so a tap, a digit or a long press takes the word shown. A word typed once
 * and read by its initials, and imported words, used to be ranked into places the bar had already shown.
 */
class CandidatesReadOnUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    @Test
    @Uat("PY-348")
    fun afterTheFirstLongerReadingsComeFirst() = with(EngineReplay()) {
        type("tianqibc")
        assertTrue("first ${candidates.first()}", candidates.first().startsWith("天气"))
        val word = candidates.indexOf("天气")
        val one = candidates.indexOf("天")
        assertTrue("天气 at $word before 天 at $one in $candidates", word in 1 until one)
    }

    private fun HostReplay.send(codes: String) {
        codes.codePoints().forEach { key(EngineReplay.symOf(it)) }
        pause()
    }

    private fun HostReplay.learn(codes: String, word: String) {
        send(codes)
        pick(word)
        space()
        backspace(text.length)
    }

    private fun HostReplay.texts(from: Int, count: Int) = engines.candidates(im, from, count).map { it.text }

    private fun luan17() = HostReplay(engines = settings(EngineSettings(shuangpin = EngineSettings.LUAN17)), im = InputMethodCatalog.SHUANGPIN)

    /** The user's recording: 相反 typed once, then x f t q, the panel opened at the bar's 5, 秀 tapped. */
    @Test
    @Uat("SP-90")
    fun luan17sTapOnTheExpandedPanelPicksTheWordItShowed() = with(luan17()) {
        learn("xcfn", "相反")
        send("xftq")
        assertEquals("xiu tian", preedit)
        // the bar's Candidates event fetched these (the host sends so many); 相反 is in them from the first read
        val bar = core.candidates(0, 16).map { it.text }
        assertEquals("$bar", 6, bar.indexOf("相反"))
        // the expanded panel from the bar's 6th (CandidatesPagingSource, 48 a page)
        val grid = core.candidates(5, 48).map { it.text }
        assertEquals(bar.drop(5), grid.take(bar.size - 5))
        val shown = bar.take(5) + grid
        assertEquals("a word twice", emptyList<String>(), shown.groupBy { it }.filterValues { it.size > 1 }.keys.toList())
        val at = 5 + grid.indexOf("秀")
        assertTrue("秀 shown on the panel: $grid", at > 6)
        assertTrue(core.select(at, "秀"))
        pause()
        assertEquals("the tapped 秀 taken for x f", "秀tian", preedit)
    }

    @Test
    @Uat("SP-90")
    fun luan17sTapOnTheEighthOfTheBarOnceThePanelWasReadPicksIt() = with(luan17()) {
        learn("xcfn", "相反")
        send("xftq")
        val eighth = core.candidates(0, 16)[7].text
        core.candidates(5, 48)
        assertTrue(core.select(7, eighth))
        pause()
        assertTrue("$eighth tapped: 「$text」「$preedit」", (text + preedit).startsWith(eighth))
    }

    private class Board(val name: String, val im: String, val shuangpin: String, val keys: (String) -> String)

    private fun nine(s: String) = NineKeyLetters.STANDARD.typings(s).first().map { String(Character.toChars(Keyboard.pinyinNineKey(it))) }.joinToString("")
    private fun g18(s: String) = NineKeyLetters.G18.typings(s).first().map { String(Character.toChars(Keyboard.pinyin18Key(it))) }.joinToString("")
    private fun sp14(s: String) = NineKeyLetters.G14.typings(s).first().map { String(Character.toChars(Keyboard.shuangpin14Key(it))) }.joinToString("")

    private val boards = listOf(
        Board("全拼", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA) { it },
        Board("九键", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA, ::nine),
        Board("14 键", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA) { NineKeyLetters.G14.typings(it).first() },
        Board("18 键", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA, ::g18),
        Board("自然码", InputMethodCatalog.SHUANGPIN, EngineSettings.ZIRANMA) { it },
        Board("小鹤", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE) { it },
        Board("小鹤 14 键", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE, ::sp14),
        Board("小鹤 18 键", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE) { NineKeyLetters.G18.typings(it).first() },
        Board("小鹤九键", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE) { NineKeyLetters.NINE_SP.typings(it).first() },
        Board("乱序17", InputMethodCatalog.SHUANGPIN, EngineSettings.LUAN17) { it },
    )

    private val words = listOf(
        "相反" to "xiang fan", "大陆" to "da lu", "可能" to "ke neng", "比较" to "bi jiao", "美丽" to "mei li",
        "规律" to "gui lv", "发现" to "fa xian", "特别" to "te bie", "努力" to "nu li", "回来" to "hui lai",
    )

    private fun spell(scheme: String, syllables: String) =
        syllables.split(" ").joinToString("") { ShuangpinKeys.of(EngineSettings.SCHEMES.getValue(scheme), it) }

    private fun Board.typed(syllables: String) = keys(if (im == InputMethodCatalog.SHUANGPIN) spell(shuangpin, syllables) else syllables.replace(" ", ""))

    private fun Board.initials(syllables: String) =
        keys(syllables.split(" ").joinToString("") { s -> if (im == InputMethodCatalog.SHUANGPIN) spell(shuangpin, s).take(1) else s.take(1) })

    /** Every keyboard: words typed once, then their initials and tian; the indexes the bar fetched keep their words as the panel reads on. */
    @Test
    fun noKeyboardMovesWhatTheBarFetchedForAWordTypedOnce() {
        val moved = ArrayList<String>()
        for (b in boards) with(HostReplay(engines = settings(EngineSettings(shuangpin = b.shuangpin)), im = b.im)) {
            for ((word, syllables) in words) {
                send(b.typed(syllables))
                if (word in candidates.take(60)) pick(word)
                space()
                backspace(text.length)
            }
            for ((word, syllables) in words) {
                send(b.initials(syllables) + b.typed("tian"))
                val first = texts(0, 7)
                val bar = texts(0, 39)
                val all = texts(0, 150)
                val at = first.indices.firstOrNull { first[it] != bar[it] } ?: bar.indices.firstOrNull { bar[it] != all.getOrNull(it) }
                if (at != null) moved += "${b.name} $word: $at ${bar.getOrNull(at)} → ${all.getOrNull(at)}"
                backspace(20)
            }
        }
        assertTrue(moved.joinToString("\n"), moved.isEmpty())
    }

    /** 小鹤 on the 18 keys (QQ 群's report): 特别 typed once; t b then tian, a word at 7 or past it on the panel and on the bar is the one put in. */
    @Test
    @Uat("SP-91")
    fun xiaohe18sPanelAndBarPastTheSixthPickTheWordShown() {
        val b = boards.single { it.name == "小鹤 18 键" }
        with(HostReplay(engines = settings(EngineSettings(shuangpin = b.shuangpin)), im = b.im)) {
            learn(b.typed("te bie"), "特别")
            send(b.initials("te bie") + b.typed("tian"))
            val bar = core.candidates(0, 16).map { it.text }
            val grid = core.candidates(5, 48).map { it.text }
            val onGrid = (7 until 5 + grid.size).first { grid[it - 5].codePointCount(0, grid[it - 5].length) == 1 }
            val word = grid[onGrid - 5]
            assertTrue(core.select(onGrid, word))
            pause()
            assertTrue("tapped $word at $onGrid: $preedit", preedit.startsWith(word))
            backspace(20)
            send(b.initials("te bie") + b.typed("tian"))
            core.candidates(0, 16)
            core.candidates(5, 48)
            // the panel closed again, no key: the bar's 8th
            assertEquals(bar, core.candidates(0, 16).map { it.text })
            assertTrue(core.select(7, bar[7]))
            pause()
            assertTrue("tapped ${bar[7]}: text=$text preedit=$preedit", preedit.startsWith(bar[7]) || text.startsWith(bar[7]))
        }
    }

    /** A digit on the second page after the bar or panel read on, or a long press scanned look-alikes (200): the word shown. */
    @Test
    @Uat("HK-50")
    fun aDigitOnTheSecondPageTakesTheWordShown() = with(luan17()) {
        learn("xcfn", "相反")
        send("xftq")
        val page = engines.onEvent(im, EngineEvent.PAGE_DOWN, 0).candidates
        texts(0, 16)
        texts(5, 48)
        texts(0, 200)
        val s = engines.onEvent(im, EngineEvent.CHAR, '1'.code)
        assertEquals("digit 1 took the ${page[0]} shown first on page 2", "${page[0]}tian", s.preedit)
    }

    /** The app's long-press menu (Engines.learning, as KotlinHost calls it) on a word the panel shows after reading on: done, on that word. */
    @Test
    fun aLongPressBlockOnThePanelBlocksTheWordShown() = with(luan17()) {
        learn("xcfn", "相反")
        send("xftq")
        core.candidates(0, 16)
        val grid = core.candidates(5, 48).map { it.text }
        val at = 5 + grid.indexOf("秀")
        val result = engines.learning(im, LearningOp.Block(at, "秀")) { event, index, text -> core.actOnCandidate(index, event, text) }
        assertTrue("the block of 秀 done, not refused: $result", result is LearningResult.Done)
        backspace(10)
        send("xftq")
        val after = texts(0, 200)
        assertTrue("相反 never blocked in 秀's place: $after", "相反" in after)
        assertTrue("秀 blocked: ${after.take(20)}", "秀" !in after)
    }

    // texts read whole as shi jian that no dictionary has, for an import
    private val imported = "时石十实食使史拾".flatMap { a -> "剑舰箭荐涧谏饯鉴溅渐".map { b -> "$a$b" } }.take(40)

    private fun fullPinyinWithImports() = HostReplay().also { h ->
        h.engines.importWords(imported.asSequence().map { "$it shi jian" }, "shijian.txt")
    }

    /** What a list fetched as the bar and panel fetch it holds at each read: the indexes that moved from the read before. */
    private fun HostReplay.movesAsRead(): List<String> {
        // the host's chunks (KeyRouter.CHUNK 32), the panel's 5+48, a long press's 200
        val reads = listOf(16, 32, 53, 64, 96, 101, 128, 149, 200, 300)
        var before = texts(0, reads[0])
        val moved = ArrayList<String>()
        for (n in reads.drop(1)) {
            val now = texts(0, n)
            val at = before.indices.filter { before[it] != now.getOrNull(it) }
            if (at.isNotEmpty()) moved += "${before.size}→$n: ${at.first()}..${at.last()} (${before[at.first()]}→${now[at.first()]})"
            before = now
        }
        return moved
    }

    private val whole = listOf("shijian", "sj", "shij")
    private val inputs = whole + listOf("sjgl", "shijianguanli")

    /** 全拼 and 简拼 with imported words: they stay where the bar showed them, and come within the first chunks. */
    @Test
    @Uat("WD-69")
    fun importedWordsStayWhereTheBarShowedThemAndATapTakesThem() {
        val moved = ArrayList<String>()
        val late = ArrayList<String>()
        val wrong = ArrayList<String>()
        for (keys in inputs) with(fullPinyinWithImports()) {
            send(keys)
            val m = movesAsRead()
            if (m.isNotEmpty()) moved += "$keys: $m"
            // reading all the keys, among the first pages; reading the first two syllables, behind the sentences
            val first = texts(0, 300).indexOfFirst { it in imported }
            if (first !in 0 until if (keys in whole) 40 else 101) late += "$keys: the first imported word at $first"
            backspace(keys.length)
            // the bar's chunks, then the panel reading on; a tap on the import it showed
            send(keys)
            val shown = core.candidates(0, 101).map { it.text }
            texts(0, 300)
            val i = shown.indexOfFirst { it in imported }
            if (i >= 0) {
                assertTrue(core.select(i, shown[i]))
                pause()
                if (!text.startsWith(shown[i]) && !preedit.startsWith(shown[i])) wrong += "$keys: tapped ${shown[i]}@$i, got text=$text preedit=$preedit"
            }
        }
        assertTrue(moved.joinToString("\n"), moved.isEmpty())
        assertTrue(late.joinToString("\n"), late.isEmpty())
        assertTrue(wrong.joinToString("\n"), wrong.isEmpty())
    }

    /** A user who typed, pinned and added words, full pinyin and 小鹤: no input moves what the bar fetched as the list is read on. */
    @Test
    fun noHabitMovesWhatTheBarFetched() {
        data class Way(val name: String, val im: String, val sp: String?)
        val ways = listOf(Way("全拼", InputMethodCatalog.PINYIN, null), Way("小鹤", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE))
        val learnt = listOf(
            "相反" to "xiang fan", "可能" to "ke neng", "时间" to "shi jian", "实践" to "shi jian", "世间" to "shi jian",
            "王小明" to "wang xiao ming", "汪" to "wang", "努力" to "nu li", "试剑" to "shi jian",
        )
        // syllables, and how many of the first are typed by their initial alone
        val typings = listOf(
            "shi jian" to 0, "shi jian" to 2, "shi jian" to 1, "shi jian guan li" to 4, "wang xiao ming chi fan" to 0, "xiang fan tian" to 2,
            "ke neng xing" to 2, "nu li gong zuo" to 4, "shi jian guan li" to 0, "xiang fa" to 0, "wang xiao ming" to 3,
        )
        val moved = ArrayList<String>()
        for (w in ways) with(HostReplay(engines = settings(EngineSettings(shuangpin = w.sp ?: EngineSettings.ZIRANMA)), im = w.im)) {
            engines.importWords(imported.asSequence().map { "$it shi jian" }, "shijian.txt")
            engines.addWord("鲸时间", "jing shi jian")
            engines.addWord("时剑屿", "shi jian yu")
            fun keys(syllables: String) = if (w.sp == null) syllables.replace(" ", "") else spell(w.sp, syllables)
            for ((word, syllables) in learnt) {
                repeat(2) {
                    send(keys(syllables))
                    if (word in texts(0, 200)) pick(word)
                    space()
                    backspace(text.length)
                }
            }
            for ((input, initials) in typings) {
                val typed = input.split(" ").withIndex().joinToString("") { (i, s) -> keys(s).let { k -> if (i < initials) k.take(1) else k } }
                send(typed)
                movesAsRead().takeIf { it.isNotEmpty() }?.let { moved += "${w.name} $typed: $it" }
                backspace(typed.length + 2)
            }
        }
        assertTrue(moved.joinToString("\n"), moved.isEmpty())
    }
}
