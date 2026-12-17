/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine

import org.fcitx.fcitx5.android.debug.TestRustDoors
import org.fcitx.fcitx5.android.engine.data.EngineTestData
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.reading.CardReading
import org.fcitx.fcitx5.android.engine.stroke.StrokeShape
import org.fcitx.fcitx5.android.engine.user.DictionaryCompiler
import org.fcitx.fcitx5.android.engine.user.PinyinBase
import java.io.File

// The engine's own values, as the tests make them up by hand.

fun syllable(spelling: String): Int = CommonWords.syllables("字", spelling)!!.single()

fun cardReading(spelling: String, tone: Int) = CardReading(syllable(spelling), tone)

/** `P P S H H SG`. */
fun strokeShapes(codes: String): List<StrokeShape> = codes.split(' ').map { c -> StrokeShape.entries.first { it.code == c } }

/** The kind a grouped 双拼 keyboard's keys are filed under. */
fun shuangpinKeys(scheme: String, tag: String) = "spk:$scheme:$tag"

/** 98's tables, no input methods: what is learned under them is listed by them. */
val WUBI_98 = listOf(InputMethodCatalog.WUBI98, InputMethodCatalog.WUBI_PINYIN98)

/** A pinyin base of [name]'s words ([EngineTestData]). */
fun pinyinBase(name: String = EngineTestData.WORDS): PinyinBase {
    val file = File.createTempFile("base", ".data")
    try {
        file.writeBytes(EngineTestData.bytes(name))
        return DictionaryCompiler.base(TestRustDoors.region(file))
    } finally {
        // mapped already
        file.delete()
    }
}

/** [value] first under [key], as the keyboard's 置顶 writes it. */
fun CustomPhrases.pinned(key: String, value: String): CustomPhrases {
    val first = all.indexOfFirst { it.key == key }.takeIf { it >= 0 } ?: all.size
    val left = all.filterNot { it.key == key && it.value == value }
    return CustomPhrases.parse(CustomPhrases.format(left.take(first) + CustomPhrases.Phrase(key, 1, value) + left.drop(first)))
}

fun CustomPhrases.without(key: String, value: String): CustomPhrases =
    CustomPhrases.parse(CustomPhrases.format(all.filterNot { it.key == key && it.value == value }))

/** [text] without [replacement], and without the word where it was the last. */
fun CommonWords.without(text: String, replacement: String): CommonWords {
    val left = words.mapNotNull { w ->
        if (w.text != text) w else w.replacements.filter { it != replacement }.takeIf { it.isNotEmpty() }?.let { CommonWords.Word(w.text, w.syllables, it) }
    }
    return CommonWords.parse(left.joinToString("\n")).words
}
