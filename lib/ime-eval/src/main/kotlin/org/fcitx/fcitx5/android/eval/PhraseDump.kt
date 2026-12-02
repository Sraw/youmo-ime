/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.phrase.AsideCandidates
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.phrase.CommonWordBook
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.phrase.EmojiCandidates
import org.fcitx.fcitx5.android.engine.phrase.EmojiData
import org.fcitx.fcitx5.android.engine.phrase.KeyedParts
import org.fcitx.fcitx5.android.engine.phrase.PartsLookup
import org.fcitx.fcitx5.android.engine.phrase.PhraseBook
import org.fcitx.fcitx5.android.engine.phrase.ShuangpinParts
import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import java.io.File
import java.io.IOException
import java.util.Calendar
import java.util.Locale
import java.util.TimeZone

/** What a phrase dump reads: each text file's text (empty where absent), charinfo.data and pinyin.data where given. */
internal class PhraseFiles(
    val chaizi: String = "",
    val emoji: String = "",
    val phrases: String = "",
    val common: String = "",
    // `word<TAB>pinyin` lines: the dictionary's reading for a common word written without one
    val guesses: String = "",
    val charInfo: CharInfo? = null,
    val data: PinyinData? = null,
) {
    companion object {
        /** A directory's chaizi.txt, emoji.txt, phrases.txt, common.txt and guesses.tsv, each where present. */
        fun texts(dir: File, charInfo: CharInfo?, data: PinyinData?): PhraseFiles {
            fun text(name: String) = File(dir, name).takeIf { it.isFile }?.readText().orEmpty()
            return PhraseFiles(text("chaizi.txt"), text("emoji.txt"), text("phrases.txt"), text("common.txt"), text("guesses.tsv"), charInfo, data)
        }
    }
}

/**
 * `engine/phrase`'s answers for each line of a script, in the lines lib/engine-rs's `youmo-engine phrase-dump` writes:
 * the Rust engine is held to this byte for byte (specs/rust-engine.md).
 *
 * A line is an input, echoed as `#input`; a line starting with `@` sets what follows, and is echoed. `@mode` picks
 * what an input is: `charinfo` (characters: their [CharInfo] entries), `chaizi` (letters: [Chaizi.of]),
 * `sp <scheme>` (keys: [ShuangpinParts] over the 拆字 lookup), `keyed <keyboard> <scheme|->` (keys after 拆字's
 * marker: [KeyedParts], weighed by pinyin.data's characters where given), `phrases`, `common` and
 * `emoji <none|chaizi|scheme>` (a verb and its arguments, tab-separated; see [PhraseVerbs]). `@now <y-m-d h:m:s>`
 * is the clock; `@letters <keyboard|->` the grouped keys typed on; `@spelling <scheme|->` common words' syllable
 * spelling; `@refuse on` refuses saves; `@builtins off` leaves the built-in phrases out.
 */
internal class PhraseDump(files: PhraseFiles) {
    internal val chaizi = Chaizi.read(files.chaizi)
    internal val emoji = EmojiData.read(files.emoji)
    private val charInfo = files.charInfo
    private val weights: (String) -> Float = files.data?.let { KeyedParts.weights(it) } ?: { _: String -> 0f }
    internal var refuse = false
    internal val book = PhraseBook(CustomPhrases.parse(files.phrases), CustomPhrases.BUILT_IN) { if (refuse) throw IOException("refused") }
    internal val guesses = files.guesses.lines().filter { '\t' in it }.associate { it.substringBefore('\t') to it.substringAfter('\t') }
    internal val common = CommonWordBook(CommonWords.parse(files.common, ::guess).words) { if (refuse) throw IOException("refused") }

    private var mode = "chaizi"
    internal var now = calendar("2026-12-02 13:05:09")
    internal var letters: NineKeyLetters? = null
    internal var scheme: ShuangpinScheme? = null
    internal var builtIns = true
    internal var parts: PartsLookup? = null
    private var keyed: KeyedParts? = null
    private val verbs = PhraseVerbs(this)

    // the 拆字 lookup of full pinyin, each character hinted by its letters
    internal val base = PartsLookup { l -> chaizi.of(l).map { it to l } }

    internal fun guess(words: List<String>): Map<String, String?> = words.associateWith { guesses[it] }

    fun run(script: Sequence<String>, out: Appendable) {
        for (line in script.map(String::trim).filter(String::isNotEmpty)) {
            if (line.startsWith('@')) {
                out.append(line).append('\n')
                set(line.substring(1).split(' '), out)
                continue
            }
            out.append('#').append(line).append('\n')
            when (mode) {
                "charinfo" -> charInfo(line, out)
                "chaizi" -> list(out, "C", chaizi.of(line))
                "sp" -> sp(line, out)
                "keyed" -> keyed(line, out)
                "phrases" -> verbs.phrase(line.split('\t'), out)
                "common" -> verbs.common(line.split('\t'), out)
                else -> verbs.emoji(line.split('\t'), out)
            }
        }
    }

    private fun set(args: List<String>, out: Appendable) {
        when (args[0]) {
            "mode" -> mode(args, out)
            "now" -> now = calendar("${args[1]} ${args[2]}")
            "letters" -> letters = args[1].takeIf { it != "-" }?.let(::keyboard)
            "spelling" -> scheme = args[1].takeIf { it != "-" }?.let(::scheme)
            "refuse" -> refuse = args[1] == "on"
            "builtins" -> builtIns = args[1] == "on"
            else -> error("no setting @${args[0]}")
        }
    }

    private fun mode(args: List<String>, out: Appendable) {
        mode = args[1]
        when (mode) {
            "sp" -> parts = ShuangpinParts(scheme(args[2]), base)
            "keyed" -> {
                val k = KeyedParts.of(chaizi, keyboard(args[2]), args[3].takeIf { it != "-" }?.let(::scheme), weights)
                out.append("T\t${k.truncated}\t${k.size}\n")
                keyed = k
            }
            "emoji" -> parts = when (val p = args.getOrElse(2) { "none" }) {
                "none" -> null
                "chaizi" -> base
                else -> ShuangpinParts(scheme(p), base)
            }
        }
    }

    private fun charInfo(text: String, out: Appendable) {
        val info = charInfo ?: return
        for (cp in text.codePoints()) {
            val c = String(Character.toChars(cp))
            val e = info.of(cp)
            if (e == null) {
                out.append("E\t$c\t-\n")
                continue
            }
            val parts = e.parts?.joinToString(" ") ?: "-"
            val order = e.order?.joinToString(" ") { it.ordinal.toString() } ?: "-"
            out.append("E\t$c\t${e.radical}\t${e.strokes}\t$parts\t$order\t${info.orderKeys(cp) ?: "-"}\n")
        }
    }

    private fun sp(letters: String, out: Appendable) {
        val p = parts ?: return
        val found = p.of(letters)
        found.forEachIndexed { i, (t, hint) -> out.append("C\t$i\t$t\t$hint\n") }
        out.append("N\t${found.size}\n")
        out.append("S\t${p.spelling(letters)?.joinToString(" ") ?: "-"}\n")
        out.append("P\t${spelt(p.spelt(letters, found.firstOrNull()?.first.orEmpty()))}\n")
    }

    private fun keyed(typed: String, out: Appendable) {
        val k = keyed ?: return
        val found = k.of(typed)
        list(out, "C", found)
        out.append("S\t${spelt(found.firstOrNull()?.let { k.spelling(typed, it) })}\n")
        out.append("S\t${spelt(found.lastOrNull()?.let { k.spelling(typed, it) })}\n")
    }

    internal fun list(out: Appendable, tag: String, texts: List<String>) {
        texts.forEachIndexed { i, t -> out.append("$tag\t$i\t$t\n") }
        out.append("N\t${texts.size}\n")
    }

    private fun spelt(s: List<Pair<String, Int>>?) = s?.joinToString(" ") { (syllable, end) -> "$syllable:$end" } ?: "-"

    companion object {
        fun calendar(text: String): Calendar {
            val (date, time) = text.split(' ')
            val (y, m, d) = date.split('-').map(String::toInt)
            val (h, mi, s) = time.split(':').map(String::toInt)
            return Calendar.getInstance(TimeZone.getTimeZone("UTC"), Locale.ROOT).apply {
                clear()
                set(y, m - 1, d, h, mi, s)
            }
        }

        fun scheme(name: String) = when (name) {
            "ZIRANMA" -> ShuangpinScheme.ZIRANMA
            "MICROSOFT" -> ShuangpinScheme.MICROSOFT
            "XIAOHE" -> ShuangpinScheme.XIAOHE
            "SHOUDAO" -> ShuangpinScheme.SHOUDAO
            "LUAN17" -> ShuangpinScheme.LUAN17
            else -> error("no 双拼 scheme $name")
        }

        fun keyboard(name: String): NineKeyLetters = when (name) {
            "nine" -> NineKeyLetters.STANDARD
            "g14" -> NineKeyLetters.G14
            "g18" -> NineKeyLetters.G18
            "ninesp" -> NineKeyLetters.NINE_SP
            "zhuyin" -> ZhuyinKeys.NINE
            else -> error("no keyboard $name")
        }
    }
}

/**
 * The verbs of a phrase dump's `phrases`, `common` and `emoji` lines. Candidates are blank-separated texts, `~`
 * after one not reading the whole input, `^` after one lifted by habit; texts in a file are written with `\n`.
 */
internal class PhraseVerbs(private val d: PhraseDump) {
    private class Cand(val text: String, val whole: Boolean, val lifted: Boolean, val made: Boolean = false)

    private fun cands(text: String) =
        text.split(' ').filter(String::isNotEmpty).map { Cand(it.trimEnd('~', '^'), '~' !in it, '^' in it) }

    private fun made(text: String) = Cand(text, whole = true, lifted = false, made = true)

    private fun placed(out: Appendable, tag: String, list: List<Cand>) =
        list.forEachIndexed { i, c -> out.append("$tag\t$i\t${c.text}\t${if (c.made) 1 else 0}\n") }

    private fun unescape(text: String) = text.replace("\\n", "\n")

    // a phrase of several lines kept on one
    private fun esc(text: String) = text.replace("\n", "\\n")

    // zhuyin's tone keys skipped, as pinyin on the zhuyin keys does
    private val ways: (Char) -> List<String>? = { c -> if (ZhuyinKeys.toneOf(c) > 0) emptyList() else null }

    private fun builtIns(word: String) = d.book.builtInsOf(word) { d.now }

    /** `O` offered under comma-separated keys, `L` leadsTo, `K` the keys typed, `P` keys, from, candidates: placed; `A` all, `F` the file, `pin`/`remove` key and value, `B` a word's built-ins, `X` a template, `R` a file read. */
    fun phrase(f: List<String>, out: Appendable) {
        val book = d.book
        when (f[0]) {
            "O" -> book.phrases.offered(f[1].split(','), d.now).forEachIndexed { i, o -> out.append("O\t$i\t${o.index}\t${esc(o.text)}\t${esc(o.phrase.toString())}\n") }
            "L" -> out.append("L\t${if (book.phrases.leadsTo(f.getOrElse(1) { "" })) 1 else 0}\n")
            "K" -> d.list(out, "K", book.typed(f[1], d.builtIns, d.letters, ways).second)
            "P" -> placed(out, "P", book.phrases.place(f[1].split(','), { d.now }, cands(f.getOrElse(3) { "" }), { it.text }, { it.whole }, f[2].toInt(), ::made))
            "A" -> {
                book.offered(true).all.forEach { out.append("A\t${esc(it.toString())}\n") }
                book.offered(false).all.forEach { out.append("U\t${esc(it.toString())}\n") }
            }
            "F" -> CustomPhrases.format(book.phrases.all).lines().filter(String::isNotEmpty).forEach { out.append("F\t$it\n") }
            "pin" -> book.pin(f[1], f[2])
            "remove" -> book.remove(f[1], f[2])
            "B" -> d.list(out, "B", builtIns(f[1]))
            "X" -> variables(f.getOrElse(1) { "" }, out)
            else -> CustomPhrases.parse(unescape(f[1])).all.forEach { out.append("R\t${esc(it.toString())}\n") }
        }
    }

    private fun variables(template: String, out: Appendable) {
        out.append("X\t${TextVariables.expand(template, d.now)}\n")
        for (p in TextVariables.problems(template)) out.append("Q\t${p.written}\t${if (p.dropped) 1 else 0}\n")
        out.append("Y\t${if (TextVariables.fillsIn(template)) 1 else 0}\n")
    }

    private fun spell(s: Int): String? = d.scheme.let { if (it == null) Syllables.spelling(s) else it.encode(s) }

    /** `T` typed: the replacements found; `R` words and a replacement removed; `Y` a word's keys; `F` the file; `I` a file read. */
    fun common(f: List<String>, out: Appendable) {
        val book = d.common
        when (f[0]) {
            "T" -> book.typed(f[1], d.scheme ?: Syllables, ::spell, d.letters, ways).forEachIndexed { i, found ->
                out.append("T\t$i\t${found.text}\t${found.word}\t${found.words.joinToString(" ")}\n")
            }
            "R" -> book.remove(f[1].split(' '), f[2])
            "Y" -> book.words.words.filter { it.text == f[1] }.forEach { w ->
                val full = d.scheme == null && d.letters == null
                for ((kind, key) in CommonWords.keys(w, ::spell, full) { if (full) CommonWords.fullPinyinAlso(it) else null }) out.append("Y\t${kind.ordinal}\t$key\n")
            }
            "F" -> format(book.words, out)
            else -> read(unescape(f.getOrElse(1) { "" }), out)
        }
    }

    private fun format(words: CommonWords, out: Appendable) {
        if (words.newer) out.append("W\tnewer\n") else for (l in words.format().lines()) if (l.isNotEmpty()) out.append("W\t$l\n")
    }

    private fun read(text: String, out: Appendable) {
        val read = CommonWords.parse(text, d::guess)
        for (s in read.skipped) out.append("K\t${s.line}\t${s.problem.ordinal}\t${s.text}\n")
        format(read.words, out)
        val merged = CommonWords.merged(CommonWords.EMPTY, d.common.words, read.words)
        out.append("M\t${merged.words.joinToString(" ") { it.text }}\n")
        val imported = d.common.words.importing(read.words)
        out.append("I\t${imported.added}\t${imported.updated}\t${imported.full.joinToString(" ") { it.text }}\t${imported.words.words.joinToString(" ") { it.text }}\n")
    }

    /** `S` a search, `E` a word's emoji, `P` candidates with emoji placed, `A` a key and candidates: aside ones placed. */
    fun emoji(f: List<String>, out: Appendable) {
        val emoji = d.emoji
        when (f[0]) {
            "S" -> d.list(out, "S", emoji.search(f.getOrElse(1) { "" }))
            "E" -> d.list(out, "E", emoji.of(f[1]))
            "P" -> {
                val read = cands(f.getOrElse(1) { "" })
                val (list, added) = EmojiCandidates.placed(read, read.firstOrNull(), emoji::of, { it.text }, { it.whole }, ::builtIns, { it.lifted }, ::made)
                placed(out, "P", list)
                out.append("D\t${added.joinToString(" ")}\n")
            }
            else -> {
                val placed = AsideCandidates.place(cands(f.getOrElse(2) { "" }), f[1], emoji::of, d.parts, { it.text }, { it.whole }, ::made, ::builtIns, lifted = { it.lifted })
                placed(out, "A", placed.candidates)
                for ((t, hint) in placed.aside) out.append("H\t$t\t$hint\n")
            }
        }
    }
}
