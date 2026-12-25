/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import java.io.File
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.pinyin.KeyBoxes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

/** Each key tapped in its very middle: the first candidate as with the slips not read; the place set after `touch`. */
class NeighbourCentreTapTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun lines(file: String, n: Int) = File(file).readLines().filter { it.isNotBlank() && !it.startsWith("#") }
        .map { it.split('\t')[0] }.filter { it.length in 8..30 && it.all { c -> c in 'a'..'z' } }.take(n)

    // [code]: a letter's key as its keyboard sends it
    private fun same(im: String, board: Map<Char, KeyBoxes.Box>, inputs: List<String>, scheme: String = EngineSettings.ZIRANMA, code: (Char) -> Int = Char::code) {
        val boxes = KeyBoxes(board)
        with(EngineReplay(im = im)) {
            fun first(keys: String, touched: Boolean): String? {
                focus("")
                engines.settings = engines.settings.copy(shuangpin = scheme, typos = touched)
                for (c in keys) {
                    val touch = if (touched) boxes.touch(c, 0f, 0f)?.copy(dx = 0f, dy = 0f) else null
                    key(EngineReplay.symOf(code(c)), payload = Action.Key(code(c).toChar(), touch = touch))
                }
                return candidates.firstOrNull()
            }
            for (keys in inputs) assertEquals("$scheme $keys", first(keys, touched = false), first(keys, touched = true))
        }
    }

    @Test
    fun fullPinyinTappedInTheMiddleReadsAsWithSlipsOff() =
        same(InputMethodCatalog.PINYIN, Boards.QWERTY, listOf("nikanwanle") + lines("data/pinyin-chat.tsv", 12))

    @Test
    fun shuangpinTappedInTheMiddleReadsAsWithSlipsOff() {
        // 自然码 nikwl: n's upper neighbour j reads ji kua le (击垮了) only from a tap keys above n
        same(InputMethodCatalog.SHUANGPIN, Boards.QWERTY, listOf("nikwl", "nikjwjle"))
        same(InputMethodCatalog.SHUANGPIN, Boards.QWERTY, lines("data/shuangpin-xiaohe.tsv", 12), scheme = "Xiaohe")
    }

    @Test
    fun theNineKeysTappedInTheMiddleReadAsWithSlipsOff() {
        val digits = (listOf("nikanwanle") + lines("data/pinyin-chat.tsv", 12)).map { line -> line.map { NineKeyLetters.STANDARD.key(it) }.joinToString("") }
        same(InputMethodCatalog.PINYIN, Boards.NINE, digits) { Keyboard.pinyinNineKey(it) }
    }
}
