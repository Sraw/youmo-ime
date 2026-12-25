/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Assume
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter

/** uat/06-pinyin.md: full pinyin, each case from B0 (a fresh install, the 普通文本 field focused, empty). */
class PinyinUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    @Test
    @Uat("PY-01")
    fun spaceCommitsTheFirstSentence() = with(EngineReplay()) {
        type("nihao")
        space()
        expectText("你好")
    }

    @Test
    @Uat("PY-02")
    fun aWholeSentence() = with(EngineReplay()) {
        type("womenyiqiqugongyuan")
        space()
        expectText("我们一起去公园")
    }

    @Test
    @Uat("PY-03")
    fun theFirstHalfPickedTheRestStillOffered() = with(EngineReplay()) {
        type("womenqunali")
        pick("我们")
        expectText("")
        assertEquals("我们qunali", preedit.replace(" ", "").replace("'", ""))
        val first = candidates.first()
        assertTrue("first $first", first.startsWith("去") && first.length >= 3)
    }

    @Test
    @Uat("PY-04")
    fun anotherCandidateCommitsThatOne() = with(EngineReplay()) {
        type("shi")
        val third = page[2]
        pickAt(2)
        expectText(third)
    }

    @Test
    @Uat("PY-05")
    fun backspaceDeletesTheLastLetter() = with(EngineReplay()) {
        type("nihao")
        val before = page
        backspace()
        assertEquals("niha", preedit.replace(" ", "").replace("'", ""))
        assertNotEquals(before, page)
    }

    @Test
    @Uat("PY-07")
    fun initials() = with(EngineReplay()) {
        type("zg")
        expectOnFirstPage("中国")
        backspace(2)
        type("wsm")
        expectOnFirstPage("为什么")
    }

    @Test
    @Uat("PY-10")
    fun theWordsBeforeChooseTheWord() {
        with(EngineReplay()) {
            type("daxue")
            expectFirst("大学")
        }
        with(EngineReplay()) {
            type("zuotianwanshangxialeyichang")
            space()
            expectText("昨天晚上下了一场")
            type("daxue")
            expectFirst("大雪")
        }
    }

    @Test
    @Uat("PY-14", "PY-139")
    fun pinyinTypedWrongStillGivesTheWord() = with(EngineReplay()) {
        for ((code, words) in listOf("zhagn" to listOf("张", "章"), "zhon" to listOf("中"), "jv" to listOf("句"), "nihso" to listOf("你好"))) {
            type(code)
            expectOnFirstPage(*words.toTypedArray())
            backspace(code.length)
            expectPreedit("")
        }
    }

    @Test
    @Uat("PY-22")
    fun chineseAndEnglishMixed() = with(EngineReplay()) {
        type("wodeiphone")
        space()
        expectText("我的iPhone")
    }

    @Test
    @Uat("PY-160")
    fun aSpaceTakesThePredictionShownThenTypesASpace() = with(HostReplay()) {
        engines.settings = engines.settings.copy(spacePicksPrediction = true)
        type("jintian")
        space()
        expectText("今天")
        val first = page.first()
        space()
        expectText("今天$first")
        space()
        expectText("今天$first ")
    }

    @Test
    @Uat("PY-26")
    fun wordsThatMayFollowAfterACommit() = with(EngineReplay()) {
        type("jintian")
        space()
        expectText("今天")
        val offered = page
        assertTrue("nothing offered after 今天", offered.isNotEmpty())
        pickAt(0)
        expectText("今天" + offered.first())
    }

    @Test
    @Uat("PY-06")
    fun anApostropheSeparatesSyllables() = with(EngineReplay()) {
        type("xi'an")
        expectPreedit("xi'an")
        expectFirst("西安")
    }

    @Test
    @Uat("PY-11")
    fun aChatsBoxSentGivesNoWordsBefore() = with(EngineReplay()) {
        type("zuotianwanshangxialeyichang")
        space()
        expectText("昨天晚上下了一场")
        sent()
        type("daxue")
        expectFirst("大学")
        backspace(5)
        type("zuotianwanshangxialeyichang")
        space()
        type("daxue")
        expectFirst("大雪")
    }

    @Test
    @Uat("PY-12")
    fun theLowLevelStillTypesASentence() = with(EngineReplay(settings(EngineSettings(modelLevel = ModelLevel.LOW)))) {
        type("womenyiqiqugongyuan")
        space()
        expectText("我们一起去公园")
    }

    @Test
    @Uat("PY-432")
    fun aSpaceAfterChineseRanksAsAComma() {
        fun after(text: String) = with(EngineReplay()) {
            focus(text)
            type("daxue")
            candidates.first()
        }
        assertEquals("大雪", after("昨天晚上下了一场"))
        for (mark in listOf("，", " ", "  ", "\u3000", "\u00a0")) assertEquals("after \"$mark\"", "大学", after("昨天晚上下了一场$mark"))
    }

    @Test
    @Uat("PY-433")
    fun aSpaceTypedRanksWhatFollowsAsACommaTypedDoes() {
        fun after(keys: HostReplay.() -> Unit) = with(HostReplay()) {
            type("zuotianwanshangxialeyichang")
            space()
            keys()
            type("daxue")
            candidates.first() to text
        }
        val written = "昨天晚上下了一场"
        assertEquals("大雪" to written, after { })
        assertEquals("大学" to "$written ", after { space() })
        assertEquals("大学" to "$written，", after { type(",") })
        assertEquals("大雪" to written, after { space(); backspace() })
    }

    @Test
    @Uat("PY-18")
    fun aWordOftenMisreadShowsItsReading() = with(EngineReplay()) {
        type("jiaose")
        expectAmong("角色")
        assertEquals("jué sè", readingOf("角色"))
        backspace(6)
        // 简拼 and a syllable half typed: the misreading is already plain
        type("xxxuez")
        expectAmong("莘莘学子")
        assertEquals("shēn shēn xué zǐ", readingOf("莘莘学子"))
    }

    @Test
    @Uat("PY-19")
    fun eachSwitchTurnedOffTakesItsCandidates() {
        with(EngineReplay(settings(EngineSettings(typos = false)))) {
            type("zhagn")
            assertTrue("zhagn: $page", "张" !in page && "章" !in page)
        }
        with(EngineReplay(settings(EngineSettings(latinWords = false)))) {
            type("iphone")
            expectNotAmong("iPhone")
        }
        with(EngineReplay(settings(EngineSettings(prediction = false)))) {
            type("jintian")
            space()
            expectText("今天")
            assertTrue("predicted $page", page.isEmpty())
        }
        with(EngineReplay(settings(EngineSettings(emoji = false)))) {
            type("haha")
            assertTrue("emoji among ${candidates.take(12)}", candidates.none(::isEmoji))
        }
        with(EngineReplay(settings(EngineSettings(chaizi = false)))) {
            type("uniuniuniu")
            expectNotAmong("犇")
        }
    }

    @Test
    @Uat("PY-20", "ST-32")
    fun fuzzyZZh() = with(EngineReplay(settings(EngineSettings(fuzzy = setOf(Fuzzy.Z_ZH))))) {
        type("zongguo")
        expectOnFirstPage("中国")
    }

    @Test
    @Uat("PY-21")
    fun fuzzyOffByDefault() = with(EngineReplay()) {
        type("zongguo")
        assertTrue("first page $page", page.isNotEmpty() && "中国" !in page)
    }

    @Test
    @Uat("PY-24")
    fun uThenStrokes() = with(EngineReplay()) {
        type("uhsp")
        expectAmong("才", "本", "村")
        for (c in listOf("才", "本", "村")) assertTrue("no reading above $c", readingOf(c).isNotBlank())
    }

    @Test
    @Uat("PY-27")
    fun typingPutsTheWordsThatMayFollowAway() = with(EngineReplay()) {
        type("jintian")
        space()
        val predicted = page
        assertTrue("nothing offered after 今天", predicted.isNotEmpty())
        type("h")
        expectPreedit("h")
        assertNotEquals(predicted, page)
    }

    @Test
    @Uat("PY-37")
    fun vulgarWordsAreNotOnTheFirstPage() = with(EngineReplay()) {
        type("cao")
        val vulgar = listOf("肏", "屌", "操你", "操逼", "操蛋", "草泥马", "肏你")
        assertTrue("first page $page", page.isNotEmpty() && page.none { it in vulgar })
        while (preedit.isNotEmpty()) backspace()
        // spelt in other characters, which the engine puts together: each was on the first page, most of them first
        val spellings = listOf(
            "caobi" to listOf("草逼", "艹逼", "操逼"),
            "ribi" to listOf("日逼"),
            "caomeinv" to listOf("操美女", "草美女", "艹美女"),
            "caomeimei" to listOf("操妹妹", "草妹妹"),
            "saobi" to listOf("骚比", "臊逼", "骚逼"),
            "dajiba" to listOf("大鸡吧", "大鸡八", "大鸡巴"),
            "jiba" to listOf("鸡吧", "鸡八", "鸡巴"),
            "luoliao" to listOf("裸聊"),
            "cuiqingshui" to listOf("催情水"),
        )
        for ((keys, words) in spellings) {
            type(keys)
            assertTrue("$keys: $page", page.isNotEmpty() && page.none { it in words })
            while (preedit.isNotEmpty()) backspace()
        }
        val everyday = listOf(
            "wocao" to "卧槽",
            "caomei" to "草莓",
            "ticao" to "体操",
            "caoxin" to "操心",
            "ribi" to "日币",
            "bijin" to "逼近",
            "niubi" to "牛逼",
            "made" to "妈的",
        )
        for ((keys, word) in everyday) {
            type(keys)
            expectFirst(word)
            while (preedit.isNotEmpty()) backspace()
        }
    }

    @Test
    @Uat("PY-37")
    fun predictionsGoOnToNothingObscene() {
        val obscene = setOf("逼", "屄", "穴", "性爱", "色", "色情", "午夜", "久久", "无码", "人妻", "色图", "操", "啪啪", "激情", "偷拍")
        // nor, though together.tsv has some of their pairs back, a word of coarse.txt, whole or made with the word before it
        // (艹 itself, put in, is the user's)
        val lines = File("../ime-core/src/main/resources/org/fcitx/fcitx5/android/engine/lattice/coarse.txt").readLines()
            .filter { it.isNotBlank() && it[0] != '#' }
        val (whole, anywhere) = lines.partition { it.startsWith("= ") }
        // coarse only as a whole candidate: not offered itself, though it may be made with the word before
        val alone = whole.mapTo(HashSet()) { it.removePrefix("= ") }
        val coarse = anywhere
            .flatMapTo(HashSet()) { line ->
                val sides = line.split(" + ").map { it.split(' ') }
                if (sides.size == 1) listOf(line) else sides[0].flatMap { a -> sides[1].map { a + it } }
            }
        assertTrue("艹你妈" in coarse && "傻逼" in coarse && "日死" in alone)
        val everyday = listOf(
            "cao" to "艹" to "了", "cao" to "操" to "作", "cao" to "草" to "的", "qu" to "去" to "看", "da" to "打" to "电话",
            "de" to "的" to "人", "da" to "大" to "的", "gou" to "狗" to "的", "ni" to "你" to "的", "zhe" to "这" to "是",
            "sao" to "骚" to "操作", "oumei" to "欧美" to "时尚", "chengren" to "成人" to "教育", "yazhou" to "亚洲" to "第一",
            "guochan" to "国产" to "手机",
        )
        for ((typed, next) in everyday) with(EngineReplay()) {
            val (keys, word) = typed
            type(keys)
            pick(word)
            assertTrue("after $word: $candidates", (candidates - word).none { it in obscene || it in coarse || it in alone || word + it in coarse })
            assertTrue("after $word: $candidates", next in candidates)
        }
        // whose it is, then what novels write next
        val organs = setOf("阴道", "阴道口", "阴茎", "龟头", "阴唇", "阴户", "乳房", "乳头", "丝袜", "内裤", "骚")
        for ((keys, word) in listOf("gugu" to "姑姑", "biaojie" to "表姐", "saozi" to "嫂子", "gonggong" to "公公")) with(EngineReplay()) {
            type(keys)
            pick(word)
            type("de")
            pick("的")
            assertTrue("after ${word}的: $candidates", candidates.isNotEmpty() && candidates.none { it in obscene || it in coarse || it in alone || it in organs })
        }
    }

    @Test
    @Uat("PY-44")
    fun chaiziByTheParts() = with(EngineReplay()) {
        type("uniuniuniu")
        expectFirst("犇")
        assertTrue("no reading above 犇", readingOf("犇").isNotBlank())
        while (preedit.isNotEmpty()) backspace()
        type("ujinjinjin")
        expectFirst("鑫")
    }

    @Test
    @Uat("PY-45")
    fun notPartsArePinyinAsEver() = with(EngineReplay()) {
        type("usb")
        expectPreedit("usb")
        assertTrue("usb: ${candidates.take(6)}", candidates.any { "usb" in it.lowercase() })
    }

    @Test
    @Uat("PY-46")
    fun anEmojiCandidateIsNotLearnedFirst() = with(EngineReplay()) {
        type("dianzan")
        val at = candidates.indexOf("👍")
        assertTrue("👍 at $at of ${candidates.take(8)}", at >= 2)
        assertTrue("first ${candidates.first()}", !isEmoji(candidates.first()))
        pick("👍")
        expectText("👍")
        focus("")
        type("dianzan")
        assertNotEquals("👍", candidates.first())
    }

    @Test
    @Uat("PY-48")
    fun theDateTimeAndWeekdayBuiltIn() = onOneDay { today -> with(EngineReplay()) {
        type("rq")
        expectFirst("日期")
        val shown = candidates.subList(1, 8)
        for (d in dates(today)) assertTrue("rq: $d not in $shown", d in shown)
        // the lunar day last of them; which day it is, core's lunar tests hold
        assertTrue("$shown", Regex("农历..年闰?.月[初十二廿三].").matches(shown[shown.indexOf(dates(today).last()) + 1]))
        space()
        expectText("日期")
        val now = LocalTime.now()
        type("sj")
        val times = (-1L..1L).map { now.plusMinutes(it).format(DateTimeFormatter.ofPattern("HH:mm")) }
        assertTrue("sj: ${candidates.take(4)} (now $now)", candidates.drop(1).any { it in times })
        assertTrue("sj: ${candidates.take(4)}", candidates.drop(1).any { Regex("""\d\d时\d\d分""").matches(it) })
        backspace(2)
        type("xq")
        val day = "一二三四五六日"[today.dayOfWeek.value - 1]
        assertTrue("xq: ${candidates.take(4)}", "星期$day" in candidates.drop(1) && "周$day" in candidates.drop(1))
    } }

    @Test
    @Uat("PY-49")
    fun aBuiltInPhraseDeletedIsOneTurnedOffInTheCustomPhrases() = onOneDay { day -> with(EngineReplay()) {
        val (long, dashed, chinese) = dates(day)
        type("rq")
        learn(LearningOp.Unpin(candidates.indexOf(dashed), dashed))
        while (preedit.isNotEmpty()) backspace()
        type("rq")
        expectNotAmong(dashed)
        expectAmong(long, chinese)
        // 自定义短语: the rq line there, turned off; turned on again
        val off = UatEngines.phrases.lines().single { it.startsWith("rq,") && "month_mm" in it }
        assertTrue("not turned off: $off", off.startsWith("rq,-"))
        UatEngines.phrases = UatEngines.phrases.replace(off, off.replace("rq,-", "rq,"))
        engines.reload()
        focus("")
        type("rq")
        expectAmong(dashed)
    } }

    @Test
    @Uat("PY-50")
    fun pinyinGlide() = with(EngineReplay()) {
        glide("nihao")
        expectPreedit("ni'hao")
        expectFirst("你好")
        val other = candidates[1]
        while (preedit.isNotEmpty()) backspace()
        glide("wo")
        glide("men")
        expectAmong("我们")
        focus("")
        glide("nihao")
        pick(other)
        expectText(other)
        expectPreedit("")
    }

    @Test
    @Uat("PY-52")
    fun theBuiltInDatesTurnedOff() = onOneDay { day ->
        val today = dates(day)
        with(EngineReplay(settings(EngineSettings(builtInPhrases = false)))) {
            type("rq")
            expectNotAmong(*today.toTypedArray())
            backspace(2)
            type("xq")
            assertTrue("xq: ${candidates.take(6)}", candidates.none { it.startsWith("星期") && it.length == 3 })
            backspace(2)
            type("riqi")
            expectAmong("日期")
            expectNotAmong(*today.toTypedArray())
            engines.settings = EngineSettings()
            focus("")
            type("rq")
            expectAmong(today[1])
        }
    }

    // readings in their characters' own tones, no 轻声 (but for 们); that they are typed with ˙ too is youmo-eval data-check's
    @Test
    @Uat("PY-110")
    fun aReadingIsInItsCharactersOwnTones() {
        for ((style, want) in listOf(ReadingStyle.PINYIN to listOf("zhuō zǐ", "dōng xī", "wǒ men"), ReadingStyle.ZHUYIN to listOf("ㄓㄨㄛ ㄗˇ", "ㄉㄨㄥ ㄒㄧ", "ㄨㄛˇ ˙ㄇㄣ"))) {
            with(EngineReplay(settings(EngineSettings(candidateReading = style)))) {
                for ((case, reading) in listOf("zhuozi" to "桌子", "dongxi" to "东西", "women" to "我们").zip(want)) {
                    val (keys, word) = case
                    type(keys)
                    expectAmong(word)
                    assertEquals("$style $word", reading, readingOf(word))
                    backspace(keys.length)
                }
            }
        }
    }

    // typed with ˙, in their own tone or with none: the same word first each way, on both zhuyin keyboards
    @Test
    @Uat("PY-109")
    fun aNeutralToneTypedOrNotPutsTheWordFirst() {
        val typings = mapOf("桌子" to listOf("ㄓㄨㄛˉㄗ˙", "ㄓㄨㄛˉㄗˇ", "ㄓㄨㄛㄗ"), "东西" to listOf("ㄉㄨㄥˉㄒㄧ˙", "ㄉㄨㄥˉㄒㄧˉ", "ㄉㄨㄥㄒㄧ"))
        // the keyboards' codes go to pinyin, which hands them to its zhuyin sessions (InputMethodCatalog.ZHUYIN)
        for ((im, codeOf) in listOf("大千" to ::dachenCode, "注音九键" to ::nineCode)) {
            for ((word, typed) in typings.flatMap { (w, ts) -> ts.map { w to it } }) {
                with(EngineReplay()) {
                    typed.forEach { key(EngineReplay.symOf(codeOf(it))) }
                    pause()
                    assertEquals("$im $typed", word, candidates.first())
                }
            }
        }
        // where the keys alone do not say, the tone does: a tone 子 has not (ˊ) puts 桌子 elsewhere
        with(EngineReplay()) {
            "ㄓㄨㄛˉㄗˊ".forEach { key(EngineReplay.symOf(nineCode(it))) }
            pause()
            assertNotEquals("注音九键 ㄓㄨㄛˉㄗˊ", "桌子", candidates.first())
        }
    }

    // a symbol or a tone as 大千 sends it; on 注音九键 a symbol is its group's key, a tone the tone key's
    private fun dachenCode(c: Char) = ZhuyinKeys.MARKS.indexOf(c).let { if (it >= 0) Keyboard.zhuyinTone(it + 1) else Keyboard.zhuyinKey(c) }

    private fun nineCode(c: Char) = ZhuyinKeys.MARKS.indexOf(c).let {
        if (it >= 0) Keyboard.zhuyinNineTone(it + 1) else Keyboard.zhuyinNineKey(ZhuyinKeys.GROUP_SYMBOLS.indexOfFirst { g -> c in g }.also { g -> require(g >= 0) { "$c is on no key" } })
    }

    @Test
    @Uat("PY-72")
    fun aWordNoLongerOfferedAfterAnother() = with(EngineReplay()) {
        type("nihao")
        space()
        val b = page.first()
        assertEquals(LearningResult.Done::class, learn(LearningOp.NoPredict(0, b))::class)
        commit("。")
        type("nihao")
        space()
        assertTrue("$b still after 你好: $page", b !in page)
        commit("。")
        type(checkNotNull(engines.pinyinOf(b)).replace(" ", "").replace("'", ""))
        expectAmong(b)
        val listed = engines.learning(im, LearningOp.ListItems(LearningOp.Listed.NO_PREDICT)) as LearningResult.Listed
        assertEquals("listed ${listed.items}", 1, listed.items.size)
    }

    @Test
    @Uat("PY-73")
    fun textAlreadyInTheFieldIsTheWordsBefore() = with(EngineReplay()) {
        repeat(2) {
            paste("他")
            type("dl")
            pick("点了")
        }
        paste("他")
        type("dl")
        expectFirst("点了")
    }

    @Test
    @Uat("QU-08")
    fun quickInputOffersNoEnglishWords() = with(HostReplay(engines = UatEngines.fresh(), strings = checkNotNull(ResourceHostStrings.device()))) {
        quick()
        type("hell")
        assertTrue("「$row」", row.startsWith("快速输入"))
        // kaomoji, emoji or nothing: no word of English's
        assertTrue("$page", page.none { w -> w.isNotEmpty() && w.all { it in 'a'..'z' || it in 'A'..'Z' } })
    }
}

/** A fresh install's engines with [s] in place of [UatEngines.BASELINE] whole, so a table gets EngineSettings' defaults. */
internal fun settings(s: EngineSettings) = UatEngines.fresh().also { it.settings = s }

/** [block] on today's date: the engine's built-in dates read the wall clock, so a run across midnight is skipped, not failed. */
internal fun onOneDay(block: (LocalDate) -> Unit) {
    val day = LocalDate.now()
    try {
        block(day)
    } catch (e: AssertionError) {
        Assume.assumeTrue("midnight passed during the case", LocalDate.now() == day)
        throw e
    }
}

internal fun isEmoji(text: String) = text.codePoints().anyMatch { it in 0x1F000..0x1FAFF || it in 0x2600..0x27BF }

// rq's built-in dates of [d]: 2026年10月17日, 2026-10-17, 二〇二六年十月十七日
internal fun dates(d: LocalDate): List<String> {
    val digit = "〇一二三四五六七八九"
    fun cn(n: Int) = when {
        n < 10 -> digit[n].toString()
        n < 20 -> "十" + (if (n % 10 > 0) digit[n % 10].toString() else "")
        else -> digit[n / 10] + "十" + (if (n % 10 > 0) digit[n % 10].toString() else "")
    }
    return listOf(
        "${d.year}年${d.monthValue}月${d.dayOfMonth}日",
        d.format(DateTimeFormatter.ISO_LOCAL_DATE),
        d.year.toString().map { digit[it - '0'] }.joinToString("") + "年${cn(d.monthValue)}月${cn(d.dayOfMonth)}日",
    )
}

// PY-34's name and its pieces; the field emptied and 。 typed before each, so the words before are the same
internal fun EngineReplay.wangXiaoming(): List<String> {
    focus("")
    commit("。")
    type("wangxiaoming")
    return candidates
}

/** PY-34's steps: 汪小明 picked piece by piece, twice, [seen] told the candidates before each. */
internal fun EngineReplay.learnWangXiaoming(seen: (n: Int, shown: List<String>) -> Unit = { _, _ -> }) = repeat(2) { n ->
    seen(n, wangXiaoming())
    pick("汪")
    pick("小明")
    expectText("。汪小明")
    commit("。")
}

/** The candidates of [keys] typed in a field focused afresh. */
internal fun EngineReplay.typed(keys: String): List<String> {
    focus("")
    type(keys)
    return candidates
}

/** 他 then dl, in a field focused afresh: the candidates of dl after 他, [pick] picked among them if given. */
internal fun EngineReplay.taDl(pick: String?): List<String> {
    focus("")
    type("ta")
    pick("他")
    type("dl")
    return candidates.also { if (pick != null) pick(pick) }
}
