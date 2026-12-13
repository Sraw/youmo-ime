/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.learn.Habits
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.table.TableLanguage
import org.fcitx.fcitx5.android.engine.user.UserScorer
import java.nio.ByteBuffer

/** 笔画's test words: real strokes; 必 has a second (Taiwan's) order; 二, of just hh, is rarer than 三 and 王. */
internal val strokeData: PinyinData by lazy {
    val chars = listOf(
        "一" to -2.0f, "二" to -4.0f, "三" to -3.0f, "十" to -3.2f, "王" to -3.4f, "大" to -2.6f, "天" to -2.8f,
        "人" to -2.2f, "口" to -3.1f, "日" to -3.3f, "中" to -2.4f, "国" to -2.9f, "必" to -3.6f, "心" to -3.0f,
    )
    val readings = mapOf(
        "一" to "yi", "二" to "er", "三" to "san", "十" to "shi", "王" to "wang", "大" to "da", "天" to "tian",
        "人" to "ren", "口" to "kou", "日" to "ri", "中" to "zhong", "国" to "guo", "必" to "bi", "心" to "xin",
    )
    PinyinDataBuilder().apply {
        unigram("<unk>", -7f, 0f)
        chars.forEach { (c, p) -> unigram(c, p, 0f) }
        unigram("中国", -3.0f, 0f)
        unigram("人口", -3.8f, 0f)
        unigram("人心", -4.2f, 0f)
        bigram("中", "心", -0.3f, 0f)
        bigram("中", "国", -0.2f, 0f)
        // 必 after 一 likelier than 人, by less than another order's hold-back
        bigram("一", "必", -2.0f, 0f)
        readings.forEach { (c, r) -> entry(c, syl(r)) }
        entry("中国", syl("zhong", "guo"))
        entry("人口", syl("ren", "kou"))
        entry("人心", syl("ren", "xin"))
    }.build().let { PinyinData.load(ByteBuffer.wrap(it.toByteArray())) }
}

internal val strokeReadings = mapOf(
    "一" to "yi", "二" to "er", "三" to "san", "十" to "shi", "王" to "wang", "大" to "da", "天" to "tian",
    "人" to "ren", "口" to "kou", "日" to "ri", "中" to "zhong/chong", "国" to "guo", "必" to "bi", "心" to "xin",
)

internal const val STROKE_TABLE = """...
一	h
二	hh
三	hhh
十	hs
王	hhsh
大	hpn
天	hhpn
人	pn
口	szh
日	szhh
中	szhs
国	szhhshnh
必	nznpn
必	pnznn
心	nznn
"""

/** The mainland's orders, as [org.fcitx.fcitx5.android.engine.phrase.CharInfo] has them: 必's first. */
private val MAINLAND = mapOf('必' to "nznpn")

internal fun mainland(cp: Int, pattern: CharSequence, whole: Boolean): Boolean? {
    val order = MAINLAND[cp.toChar()] ?: return null
    if (if (whole) order.length != pattern.length else order.length < pattern.length) return false
    return pattern.indices.all { pattern[it] == StrokeKeys.WILDCARD || pattern[it] == order[it] }
}

internal fun strokeTable(text: String = STROKE_TABLE, data: PinyinData = strokeData): Strokes =
    Strokes(CodeTable.load(ByteBuffer.wrap(Strokes.read(text.reader().buffered(), "stroke").build().toByteArray()))) { c ->
        val id = data.wordIndex.find(c)
        if (id < 0) Float.NEGATIVE_INFINITY else data.model.score(id)
    }

internal fun strokeWords(strokes: Strokes = strokeTable(), data: PinyinData = strokeData) =
    StrokeWords(strokes, data.vocabulary.size, data.vocabulary::word, data.model::score).also { it.build() }

internal fun strokeLanguage(learner: Learner? = null, habits: Habits = learner?.habits ?: Habits.OFF, predict: Boolean = false, simplify: (String) -> String = { it }): TableLanguage {
    val d = strokeData
    val user = learner?.model
    val readings = Predictor(d.model, d.vocabulary, d.dictionary, user)
    return TableLanguage(
        if (user == null) TextWords(d.model, d.wordIndex) else TextWords(d.model, d.wordIndex, UserScorer(d.model, user)),
        user,
        reading = { text -> d.wordIndex.find(text).takeIf { it != NO_WORD }?.let(readings::reading) },
        predictor = if (predict) readings else null,
        habits = habits,
        kind = Kinds.table(StrokeLookup.BLOCK_TABLE),
        simplify = simplify,
    )
}

internal fun strokeSession(
    learner: Learner? = null,
    options: StrokeSession.Options = StrokeSession.Options(),
    predict: Boolean = false,
    now: () -> Long = { 0L },
    simplify: (String) -> String = { it },
    added: StrokeSession.Added = StrokeSession.Added.NONE,
): StrokeSession {
    val strokes = strokeTable()
    return StrokeSession(
        StrokeIndex(strokes, ::mainland), strokeWords(strokes), strokeLanguage(learner, predict = predict, simplify = simplify), options,
        readingOf = { w -> w.map { c -> strokeReadings[c.toString()]?.substringBefore('/') }.takeIf { null !in it }?.joinToString("'") },
        now = now,
        added = added,
    )
}
