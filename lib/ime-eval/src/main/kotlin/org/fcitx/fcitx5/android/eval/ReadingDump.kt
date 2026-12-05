/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.reading.CandidateReadings
import org.fcitx.fcitx5.android.engine.reading.CardReading
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.reading.Reading
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.reading.ToneMark
import org.fcitx.fcitx5.android.engine.reading.WordCard
import org.fcitx.fcitx5.android.engine.reading.WordReading
import org.fcitx.fcitx5.android.engine.reading.Zhuyin
import org.fcitx.fcitx5.android.engine.stroke.Strokes

/**
 * `engine/reading`'s answers for each line of a script, in the lines lib/engine-rs's `youmo-engine reading-dump`
 * writes: the Rust engine is held to this byte for byte (specs/rust-engine.md).
 *
 * A line is a verb and its arguments, tab-separated, echoed as `#line`; `@style off|pinyin|zhuyin` and
 * `@before <text|->` set what follows. [CandidateReadings]: `O` a text's readings, `W` as the given words read it
 * (`银行=yin.hang`, `!` before one for no word id), `A` all of a character's, `L` a held candidate's line, `H` a
 * hint, `N` one of a hint's, `R` a character's readings in order; cards: `C` a character's (with the reading a
 * word has it in: `hang2`, `chun?`), `K` a word's; `F` a text's Han characters; [ToneMark]: `M` parse, `G` a card
 * reading, `T` a syllable toned; `Y` zhuyin read back; the data: `E` a character's readings and examples, `V` a
 * character's tones, `U` a text's tones.
 */
internal class ReadingDump(private val data: PinyinData, private val info: CharInfo, private val strokes: Strokes?) {
    private val readings = CandidateReadings(data, data.tones, ::simplify) { Predictor.charReadingsOf(data.dictionary, data.vocabulary) }
    private var style = ReadingStyle.PINYIN
    private var before = ""

    fun run(script: Sequence<String>, out: Appendable) {
        for (line in script.map(String::trim).filter(String::isNotEmpty)) {
            if (line.startsWith('@')) {
                out.append(line).append('\n')
                val arg = line.substringAfter(' ', "")
                if (line.startsWith("@style")) style = ReadingStyle.entries.first { it.name.equals(arg, ignoreCase = true) } else before = arg.takeIf { it != "-" }.orEmpty()
                continue
            }
            out.append('#').append(line).append('\n')
            val f = line.split('\t')
            if (f[0] in CARD_VERBS) cards(f, out) else verb(f, out)
        }
    }

    private fun verb(f: List<String>, out: Appendable) {
        val verb = verbs[f[0]]
        if (verb == null) data(f, out) else Verb(f, out).verb()
    }

    private class Verb(val f: List<String>, val out: Appendable) {
        val text = f.getOrElse(1) { "" }
        val arg = f.getOrElse(2) { "" }
    }

    private val verbs: Map<String, Verb.() -> Unit> = mapOf(
        "O" to { list(out, readings.of(text, style)) },
        "W" to { list(out, readings.of(text, style, words(arg))) },
        "A" to { list(out, readings.allOf(text, style, before)) },
        "L" to { out.append("L\t${readings.lineOf(text, arg, style)}\n") },
        "H" to { list(out, readings.ofHint(text, arg, style, before)) },
        "N" to { out.append("N\t${readings.oneOf(text, before, f.getOrNull(2))?.let(::spelt) ?: "-"}\n") },
        "R" to {
            val cp = text.codePointAt(0)
            val from = readings.readFrom(cp)
            out.append("R\t${String(Character.toChars(from))}\t${readings.ordered(cp, before).joinToString(" ", transform = ::spelt)}\t${readings.ordered(cp, before, card = true).joinToString(" ", transform = ::spelt)}\n")
        },
        "F" to { out.append("F\t${WordCard.firstHan(text, arg.toInt())}\t${WordCard.hanCount(text)}\n") },
        "M" to { out.append("M\t${ToneMark.parse(text)?.let { (s, t) -> "$s\t$t" } ?: "-"}\n") },
        "G" to { out.append("G\t${WordCard.readingOf(text, arg)?.let(::card) ?: "-"}\n") },
        "T" to {
            val tone = arg.toInt()
            out.append("T\t${ToneMark.pinyin(text, tone)}\t${Zhuyin.of(text)?.let { ToneMark.zhuyin(it, tone) } ?: "-"}\n")
        },
        "Y" to { out.append("Y\t${Zhuyin.syllable(text).takeIf { it >= 0 }?.let(Syllables::spelling) ?: "-"}\n") },
    )

    private fun data(f: List<String>, out: Appendable) {
        val text = f.getOrElse(1) { "" }
        when (f[0]) {
            "E" -> {
                val cp = text.codePointAt(0)
                out.append("E\t${data.charReadings.of(cp).joinToString(" ", transform = ::spelt)}\n")
                data.charReadings.of(cp, card = true).forEachIndexed { i, r -> out.append("e\t${spelt(r)}\t${data.charReadings.examples(cp, i).joinToString(" ")}\n") }
            }
            "V" -> {
                val (cp, s) = text.codePointAt(0) to Syllables.id(f[2])
                out.append("V\t${data.tones.usual(cp, s)}\t${(0..6).joinToString("") { if (data.tones.allows(cp, s, it)) "1" else "0" }}\n")
            }
            else -> {
                val ids = f.getOrElse(2) { "" }.split('.').filter(String::isNotEmpty).map(Syllables::id).toIntArray()
                val word = if (f.getOrNull(3) == "word") data.wordIndex.find(text) else -1
                out.append("U\t${data.tones.tones(text, ids, word)?.joinToString(" ") ?: "-"}\n")
            }
        }
    }

    private fun cards(f: List<String>, out: Appendable) {
        val text = f.getOrElse(1) { "" }
        if (f[0] == "K") return wordLines(WordCard.of(text, readings.of(text, ReadingStyle.PINYIN), readings.of(text, ReadingStyle.ZHUYIN), info), out)
        charLines(CharCard.of(text, before, readings, data.charReadings, info, { strokes }, f.getOrNull(2)?.let(::cardReading)), out)
    }

    // `word=syl.syl`, `!` first for a word without an id
    private fun words(spec: String): List<WordReading> = spec.split(' ').filter(String::isNotEmpty).map { w ->
        val bare = w.removePrefix("!")
        val text = bare.substringBefore('=')
        val ids = bare.substringAfter('=', "").split('.').filter(String::isNotEmpty).map(Syllables::id).toIntArray()
        WordReading(text, if (w.startsWith('!')) -1 else data.wordIndex.find(text), ids)
    }

    private fun list(out: Appendable, list: List<String>) {
        out.append("O\t${list.size}\t${list.joinToString("|")}\n")
    }

    companion object {
        private val CARD_VERBS = setOf("C", "K")

        // made-up traditional forms; 麼 to two characters, which a simplification must not change the length by
        private val SIMPLE = mapOf("說" to "说", "還" to "还", "銀" to "银", "們" to "们", "長" to "长", "進" to "进", "樹" to "树", "麼" to "么么", "龍" to "龙")

        fun simplify(text: String): String = buildString {
            var at = 0
            while (at < text.length) {
                val n = Character.charCount(text.codePointAt(at))
                val c = text.substring(at, at + n)
                append(SIMPLE[c] ?: c)
                at += n
            }
        }

        fun spelt(r: Reading) = "${Syllables.spelling(r.syllable)}${r.tone}"

        fun card(r: CardReading) = "${Syllables.spelling(r.syllable)}:${r.tone ?: "?"}"

        /** `syl` and a tone digit (`hang2`), anything else for a tone not known (`chun?`). */
        fun cardReading(s: String) = CardReading(Syllables.id(s.dropLast(1)), s.last().digitToIntOrNull())

        /** A word card as the dumps write it: `K` its lines and spoken form, a `k` line per character. */
        fun wordLines(card: WordCard, out: Appendable) {
            out.append("K\t${card.line(ReadingStyle.PINYIN)}\t${card.line(ReadingStyle.ZHUYIN)}\t${card.spoken(WORDS)}\n")
            for (r in card.rows) out.append("k\t${r.text}\t${r.pinyin}\t${r.zhuyin}\t${r.radical ?: "-"}\t${r.strokes ?: "-"}\t${r.reading?.let(::card) ?: "-"}\t${r.spoken(WORDS)}\n")
        }

        /** A character card as the dumps write it: `C`, a `c` line per reading, `s` spoken, `o` order and parts; `C -` for none. */
        fun charLines(card: CharCard?, out: Appendable) {
            if (card == null) {
                out.append("C\t-\n")
                return
            }
            val parts = card.parts?.joinToString(" ") { "${it.text}:${it.pinyin ?: "-"}" } ?: "-"
            out.append("C\t${card.text}\t${card.radical ?: "-"}\t${card.strokes ?: "-"}\t$parts\t${card.strokeOrder?.joinToString(" ") { it.ordinal.toString() } ?: "-"}\n")
            card.readings.forEachIndexed { i, r -> out.append("c\t$i\t${r.pinyin}\t${r.zhuyin}\t${r.examples.joinToString(" ")}\t${if (r.inWord) 1 else 0}\n") }
            out.append("s\t${card.spoken(WORDS)}\n")
            out.append("o\t${card.orderShown() ?: "-"}\tp\t${card.partsShown() ?: "-"}\n")
        }

        val WORDS = CharCard.Words("读音 ", "部首 ", "拆字 ", "笔顺 ", "、", "，", { "$it 画" }, { it.shown.toString() })
    }
}
