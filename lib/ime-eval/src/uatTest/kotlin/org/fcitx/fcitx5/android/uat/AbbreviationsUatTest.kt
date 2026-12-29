/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** 简拼 (通用输入): off, no keyboard offers a word by its initials, the 双拼 word typed once included; a last syllable begun still reads. */
class AbbreviationsUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun HostReplay.send(codes: String) {
        codes.codePoints().forEach { key(EngineReplay.symOf(it)) }
        pause()
    }

    private fun HostReplay.texts(count: Int) = engines.candidates(im, 0, count).map { it.text }

    private class Board(val name: String, val im: String, val shuangpin: String, val readsInitials: Boolean, val keys: (String) -> String)

    private fun nine(s: String) = NineKeyLetters.STANDARD.typings(s).first().map { String(Character.toChars(Keyboard.pinyinNineKey(it))) }.joinToString("")
    private fun g18(s: String) = NineKeyLetters.G18.typings(s).first().map { String(Character.toChars(Keyboard.pinyin18Key(it))) }.joinToString("")

    // readsInitials: x f offers 相反 with 简拼 on (the nine and grouped pinyin keys read initials only where no syllable is)
    private val boards = listOf(
        Board("全拼", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA, true) { it },
        Board("九键", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA, false, ::nine),
        Board("18 键", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA, false, ::g18),
        Board("自然码", InputMethodCatalog.SHUANGPIN, EngineSettings.ZIRANMA, true) { it },
        Board("小鹤 18 键", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE, true) { NineKeyLetters.G18.typings(it).first() },
        Board("小鹤九键", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE, true) { NineKeyLetters.NINE_SP.typings(it).first() },
        Board("乱序17", InputMethodCatalog.SHUANGPIN, EngineSettings.LUAN17, true) { it },
    )

    private fun spell(scheme: String, syllables: String) =
        syllables.split(" ").joinToString("") { ShuangpinKeys.of(EngineSettings.SCHEMES.getValue(scheme), it) }

    private fun Board.typed(syllables: String) = keys(if (im == InputMethodCatalog.SHUANGPIN) spell(shuangpin, syllables) else syllables.replace(" ", ""))

    private fun Board.initials(syllables: String) =
        keys(syllables.split(" ").joinToString("") { s -> if (im == InputMethodCatalog.SHUANGPIN) spell(shuangpin, s).take(1) else s.take(1) })

    /** 相反 typed once on each keyboard, then x f: offered with 简拼 on where the keyboard reads initials, never off; zhong then g is 中国 either way. */
    @Test
    @Uat("PY-179")
    fun offNoKeyboardOffersAWordByItsInitials() {
        val wrong = boards.flatMap { b -> listOf(true, false).flatMap { on -> b.wrongWith(on) } }
        assertTrue(wrong.joinToString("\n"), wrong.isEmpty())
    }

    @Test
    @Uat("PY-367")
    fun onGroupedKeysZCAndSStandForZhChAndShToo() {
        fun k14(s: String) = NineKeyLetters.G14.typings(s).first()
        val rows = listOf(
            g18("zg") to "中国", g18("zd") to "知道", g18("sj") to "时间", g18("sm") to "什么",
            k14("zd") to "知道",
            nine("sj") to "时间", nine("cx") to "出现",
        )
        val missing = rows.filterNot { (keys, word) ->
            with(HostReplay(im = InputMethodCatalog.PINYIN)) {
                send(keys)
                word in texts(engines.settings.pageSize)
            }
        }
        assertTrue("$missing", missing.isEmpty())
    }

    // what 简拼 [on] got wrong on this keyboard
    private fun Board.wrongWith(on: Boolean): List<String> {
        val wrong = ArrayList<String>()
        with(HostReplay(engines = settings(EngineSettings(shuangpin = shuangpin, abbreviations = on)), im = im)) {
            send(typed("xiang fan"))
            pick("相反")
            space()
            backspace(text.length)
            send(initials("xiang fan"))
            val shown = texts(30)
            if (on && readsInitials && "相反" !in shown) wrong += "$name on: no 相反 in $shown"
            if (!on && "相反" in shown) wrong += "$name off: 相反 in $shown"
            backspace(10)
            send(typed("zhong") + initials("guo"))
            texts(7).let { if ("中国" !in it) wrong += "$name ${if (on) "on" else "off"}: zhong g gave $it" }
            backspace(10)
        }
        return wrong
    }
}
