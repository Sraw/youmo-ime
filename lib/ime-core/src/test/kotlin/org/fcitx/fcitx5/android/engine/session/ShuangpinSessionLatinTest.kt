/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.pinyin.GroupedShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.LatinWords
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.UserLatinWords
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.session.Action.Select
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

/** 中英混输 in 双拼 as in full pinyin (PinyinSessionLatinTest): every scheme, the full keyboard and the grouped ones. */
class ShuangpinSessionLatinTest {

    private fun letters(word: String) = word.uppercase().map { it.toString() }.toTypedArray()

    private val data = PinyinData.load(
        ByteBuffer.wrap(
            PinyinDataBuilder()
                .unigram("<unk>", -7f, 0f)
                .unigram("我", -2f, 0f)
                .unigram("的", -1.5f, 0f)
                .unigram("你好", -3f, 0f)
                .unigram("中", -2.5f, 0f)
                .unigram("奥", -3f, 0f)
                .unigram("iPhone", -5f, 0f)
                .unigram("VS", -5.5f, 0f)
                .unigram("OK", -5f, 0f)
                .bigram("我", "的", -0.5f, 0f)
                .entry("我", syl("wo"))
                .entry("的", syl("de"))
                .entry("你好", syl("ni", "hao"))
                .entry("中", syl("zhong"))
                .entry("奥", syl("ao"))
                .entry("iPhone", syl(*letters("iphone")))
                .entry("VS", syl(*letters("vs")))
                .entry("OK", syl(*letters("ok")))
                .build().toByteArray(),
        ),
    )

    private val latin = LatinWords.of(data.dictionary)

    private val schemes = listOf("小鹤" to ShuangpinScheme.XIAOHE, "自然码" to ShuangpinScheme.ZIRANMA, "微软" to ShuangpinScheme.MICROSOFT)

    // null: the full keyboard; 微软 has no 14 keys
    private val boards = schemes.flatMap { (name, scheme) ->
        listOf(null, NineKeyLetters.G18, NineKeyLetters.G14, NineKeyLetters.NINE_SP)
            .filter { it != NineKeyLetters.G14 || scheme != ShuangpinScheme.MICROSOFT }
            .map { Board("$name ${it?.tag() ?: "26 keys"}", scheme, it) }
    }

    private class Board(val name: String, val scheme: ShuangpinScheme, val keys: NineKeyLetters?)

    private fun session(board: Board, latin: LatinWords? = this.latin, user: UserLatinWords? = null, model: UserModel? = null, keysShown: Boolean = false): PinyinSession {
        val segmenter = if (board.keys == null) {
            ShuangpinSegmenter(board.scheme, latin = latin, userLatin = user)
        } else {
            GroupedShuangpinSegmenter(board.scheme, board.keys, latin = latin, userLatin = user)
        }
        return PinyinSession(data, segmenter, spell = true, keysShown = keysShown, user = model, prediction = false)
    }

    // the scheme's keys for [pinyin]'s syllables
    private fun code(board: Board, vararg pinyin: String) = pinyin.joinToString("") { board.scheme.encode(Syllables.id(it))!! }

    private fun Session.typeOn(board: Board, letters: String): Snapshot =
        letters.map { apply(Key(board.keys?.key(it) ?: it)) }.last()

    @Test
    fun aLatinWordIsTypedInEverySchemeOnEveryKeyboard() = assertRows(
        boards.flatMap { b ->
            listOf<Pair<String, () -> Unit>>(
                Pair("${b.name}: a word in a sentence", { assertEquals("我的iPhone", session(b).typeOn(b, code(b, "wo", "de") + "iphone").candidates.first()) }),
                Pair("${b.name}: picked, it is committed as written", {
                    assertEquals("我的iPhone", session(b).also { it.typeOn(b, code(b, "wo", "de") + "iphone") }.apply(Select(0)).commit)
                }),
                // 小鹤 reads no 双拼 in iphone, 自然码 and 微软 do (chun huo ne): no word of theirs, so the Latin word first
                Pair("${b.name}: a word alone", { assertEquals("iPhone", session(b).typeOn(b, "iphone").candidates.first()) }),
                // vs is 中 in all three: the commoner first, the Latin word still offered
                Pair("${b.name}: keys reading both, the commoner first", {
                    val vs = session(b).typeOn(b, "vs").candidates
                    assertEquals("中", vs.first())
                    assertTrue(vs.toString(), "VS" in vs)
                }),
                // ok is 奥 in 自然码 and 微软, an o and a k still to go in 小鹤
                Pair("${b.name}: ok, read as 双拼 or not", {
                    val ok = session(b).typeOn(b, "ok").candidates
                    assertEquals(if (b.scheme == ShuangpinScheme.XIAOHE) "OK" else "奥", ok.first())
                    assertTrue(ok.toString(), "OK" in ok)
                }),
                Pair("${b.name}: the preedit spells the word in lower case", {
                    assertEquals("wo de iphone", session(b).typeOn(b, code(b, "wo", "de") + "iphone").preedit)
                }),
                Pair("${b.name}: 中英混输 off reads none", { assertFalse("iPhone" in session(b, latin = null).typeOn(b, "iphone").candidates) }),
                Pair("${b.name}: a sentence with no Latin word reads as before", {
                    val nihao = code(b, "ni", "hao")
                    assertEquals(session(b, latin = null).typeOn(b, nihao).candidates, session(b).typeOn(b, nihao).candidates)
                }),
                Pair("${b.name}: a key typed and taken back reads as never typed", {
                    val typed = code(b, "wo", "de") + "iphone"
                    val back = session(b).also { it.typeOn(b, typed + "x") }.apply(Action.Backspace)
                    assertEquals(session(b).typeOn(b, typed).candidates, back.candidates)
                }),
                Pair("${b.name}: a word English learned", {
                    // as LatinSync lists it: a user word in letters, and its spelling; cased, as the full keyboard offers the keys typed raw
                    val model = UserModel(data.dictionary, data.vocabulary).apply { own(UserModel.Entry("YouMo", syl(*letters("youmo")))) }
                    val user = UserLatinWords().apply { set(setOf("youmo")) }
                    val with = session(b, user = user, model = model).typeOn(b, "youmo").candidates
                    assertTrue(with.toString(), "YouMo" in with)
                    val without = session(b, model = model).typeOn(b, "youmo").candidates
                    assertFalse(without.toString(), "YouMo" in without)
                }),
            )
        },
        { it.first },
    ) { it.second() }

    // Enter: the word's letters as the preedit spells them, the rest as 编码行显示双拼按键 says (the full keyboard: the keys typed)
    @Test
    fun enterCommitsTheWordsLettersAndTheRestAsTheCodeShows() = assertRows(
        boards.flatMap { b -> listOf(false, true).map { b to it } },
        { (b, shown) -> "${b.name}, keys shown $shown" },
    ) { (b, shown) ->
        val keys = code(b, "ni", "hao")
        val rest = if (b.keys == null || shown) keys else "nihao"
        val typed = session(b, keysShown = shown)
        val snapshot = typed.typeOn(b, keys + "iphone")
        assertEquals("你好iPhone", snapshot.candidates.first())
        // the word in letters before the keys shown (PinyinSession.shown), on the grouped keys too: 自然码 ni hk iphone
        assertEquals(if (shown) "${keys.take(2)} ${keys.drop(2)} iphone" else "ni hao iphone", snapshot.preedit)
        assertEquals(rest + "iphone", typed.apply(Action.CommitRaw).commit)
    }
}
