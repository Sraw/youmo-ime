/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.Vocabulary
import org.fcitx.fcitx5.android.engine.lattice.LayerPrior
import org.fcitx.fcitx5.android.engine.lattice.PinyinDecoder
import org.fcitx.fcitx5.android.engine.learn.Before
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.DayCounts
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnRecord
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Absorbed
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Commit
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Forget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.ImportBatch
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.ImportUndo
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Imported
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.MineRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.NoPredict
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.PhraseForget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Pin
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Undo
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.WordUseRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.LearnState
import org.fcitx.fcitx5.android.engine.learn.Mine
import org.fcitx.fcitx5.android.engine.learn.Row
import org.fcitx.fcitx5.android.engine.learn.Word
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.user.CharGate
import org.fcitx.fcitx5.android.engine.user.DictionaryCompiler
import org.fcitx.fcitx5.android.engine.user.DictionaryFile
import org.fcitx.fcitx5.android.engine.user.HabitCounts
import org.fcitx.fcitx5.android.engine.user.HeldWords
import org.fcitx.fcitx5.android.engine.user.LearningUse
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files
import kotlin.random.Random

/**
 * The Rust engine's golden files for the user model (lib/engine-rs/parity/user): made-up `learn.log`s over the
 * words of `parity/fixture.data` and scripts of what the app does between their records (counts applied, the model
 * attached anew, words listed, blocked and held, priors, 双拼), with what the Kotlin model and decoder make of them
 * ([UserDump]), which `cargo test` holds the Rust ones to. `-Pparity.record=true` writes them anew.
 */
class UserParityTest {

    @Test
    fun kotlinUsesLearningAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "user")
        if (System.getProperty("parity.record") == "true") record(parity, dir)
        val data = PinyinData.load(ByteBuffer.wrap(File(parity, DATA).readBytes()))
        val merged = DictionaryFile.of(ByteBuffer.wrap(File(dir, MERGED).readBytes()))
        for (n in 0 until CASES) {
            val expected = File(dir, "case-$n.tsv").readText()
            val actual = StringBuilder().also {
                UserDump.run(data, merged.takeIf { n % 2 == 1 }, File(dir, "case-$n.fxlr").readBytes(), UserDump.script(expected), it)
            }.toString()
            val (e, a) = expected.lines() to actual.lines()
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("case-$n line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    private fun record(parity: File, dir: File) {
        dir.mkdirs()
        val data = PinyinData.load(ByteBuffer.wrap(File(parity, DATA).readBytes()))
        val words = UserDump.dictionaryWords(data)
        File(dir, MERGED).writeBytes(mergedFile(data, words, Random(SEED)))
        val merged = DictionaryFile.of(ByteBuffer.wrap(File(dir, MERGED).readBytes()))
        for (n in 0 until CASES) {
            val made = Made(Random(SEED + n), words)
            val script = made.script()
            File(dir, "case-$n.fxlr").writeBytes(made.log())
            File(dir, "case-$n.tsv").bufferedWriter().use {
                UserDump.run(data, merged.takeIf { n % 2 == 1 }, File(dir, "case-$n.fxlr").readBytes(), script.asSequence(), it)
            }
        }
    }

    // a merged dictionary of the fixture's words (some the base has, some not, some weighted) and new ones
    internal fun mergedFile(data: PinyinData, words: List<Pair<String, IntArray>>, random: Random): ByteArray {
        val lines = ArrayList<String>()
        for ((text, syllables) in words.shuffled(random).take(60)) {
            lines += "$text ${Syllables.apostrophed(syllables)} ${if (random.nextInt(4) == 0) "" else "-${random.nextInt(1, 60) / 10f}"}".trim()
        }
        val singles = words.filter { it.second.size == 1 }
        repeat(40) {
            val parts = List(2 + random.nextInt(4)) { singles.random(random) }
            val reading = parts.flatMap { it.second.asList() }.toIntArray()
            lines += "${parts.joinToString("") { it.first }} ${Syllables.apostrophed(reading)} -${random.nextInt(1, 60) / 10f}"
        }
        val work = Files.createTempDirectory("user-parity").toFile()
        try {
            val dest = File(work, "merged.ymd")
            DictionaryCompiler.compile(listOf(lines.asSequence()), dest, stamp = "parity", inBase = DictionaryCompiler.inBase(data))
            return dest.readBytes()
        } finally {
            work.deleteRecursively()
        }
    }

    /** A log of commits over the fixture's words and new ones made of its characters, and a script of what the app does between them. */
    internal class Made(private val random: Random, dictionary: List<Pair<String, IntArray>>, private val rounds: Int = 30, private val prior: String = "new=0.6,pop=-0.4") {
        private val state = LearnState()
        private val records = ArrayList<LearnRecord>()
        private val undoable = ArrayList<Pair<Commit, List<Before>>>()
        private var seq = 1L
        private var minute = 29_000_000
        private var day = 100 + random.nextInt(20)
        private var batch = 0

        private val singles = dictionary.filter { it.second.size == 1 }.map { it.first to Syllables.spelled(it.second) }
        private val multis = dictionary.filter { it.second.size in 2..4 }.shuffled(random).take(40).map { it.first to Syllables.spelled(it.second) }
        private fun joined(n: Int): Pair<String, String> = List(n) { singles.random(random) }.let { p -> p.joinToString("") { it.first } to p.joinToString(" ") { it.second } }
        private val combos = List(14) { joined(2 + random.nextInt(3)) }
        private val longs = List(5) { joined(5 + random.nextInt(3)) }
        private val known = singles.shuffled(random).take(25) + multis + combos
        private val phrases = List(4) { known.shuffled(random).take(2).let { p -> p.joinToString("") { it.first } } }
        // sentences committed whole again and again: the phrases 联想 goes on with
        private val sentences = List(5) { Words(List(2 + random.nextInt(2)) { known.random(random).let { Word(it.first, it.second) } }) }

        fun log(): ByteArray = ByteArrayOutputStream().apply {
            write(LearnRecords.FORMAT.header())
            records.forEach { write(LearnRecords.encode(it)) }
        }.toByteArray()

        fun script(): List<String> {
            val out = ArrayList<String>()
            out += "@probe " + (known + longs).distinct().joinToString(",") { "${it.first}:${Syllables.apostrophed(it.second)}" }
            out += "@attach"
            repeat(rounds) {
                val k = 1 + random.nextInt(12)
                repeat(k) { event()?.let { r -> records += r; state.apply(r).let { b -> if (r is Commit) undoable += r to b } } }
                out += "@apply $k"
                repeat(2 + random.nextInt(3)) { out += input() }
                setting()?.let { out += it }
                if (random.nextInt(4) == 0) out += "@state"
            }
            out += "@state"
            return out
        }

        private var shuangpin = false

        private fun input(): String {
            val (text, reading) = if (random.nextInt(3) == 0) longs.random(random) else known.random(random)
            val syllables = reading.split(' ')
            val typed = when {
                shuangpin -> syllables.joinToString("") { ShuangpinScheme.ZIRANMA.encode(Syllables.id(it)) ?: "" }
                (text to reading) in longs -> syllables.take(3 + random.nextInt(2)).joinToString("")
                random.nextInt(4) == 0 -> syllables.joinToString("") { it.take(1) }
                else -> syllables.joinToString("")
            }
            val context = if (random.nextBoolean()) "" else "\t${known.random(random).first},${known.random(random).first}"
            return "#${typed.ifEmpty { "a" }}$context"
        }

        private fun entry(): String = (known + longs).random(random).let { "${it.first} ${Syllables.apostrophed(it.second)}" }

        private fun setting(): String? = when (val n = random.nextInt(40)) {
            0, 1 -> "@settle"
            2 -> "@attach"
            21 -> "@rebuild"
            in 13..18 -> view(n)
            3, 4, 24, 25 -> "@hand ${longs.random(random).let { "${it.first} ${Syllables.apostrophed(it.second)}" }}"
            5 -> "@unhand ${entry()}"
            6, 7 -> "@list ${entry()}"
            8 -> "@unlist ${entry()}"
            9, 10 -> "@block ${entry()}"
            11 -> "@unblock ${entry()}"
            12 -> "@scored ${entry()} -${random.nextInt(1, 40) / 10f} ${random.nextInt(3)}"
            19, 20, 22, 23 -> "@after ${known.random(random).first}${sentences.random(random).text.let { it.substring(0, it.offsetByCodePoints(0, 1 + random.nextInt(2))) }}"
            else -> null
        }

        // how the model is looked at: held characters, priors, 双拼
        private fun view(n: Int): String = when (n) {
            13 -> "@held ${singles.shuffled(random).take(4).joinToString("") { it.first }}"
            14 -> "@held -"
            15 -> "@prior $prior"
            16 -> "@prior -"
            17 -> "@shuangpin ZIRANMA".also { shuangpin = true }
            else -> "@shuangpin -".also { shuangpin = false }
        }

        private fun words(): Words = Words(List(1 + random.nextInt(2)) { known.random(random).let { Word(it.first, it.second) } })

        private fun event(): LearnRecord? {
            minute += 1 + random.nextInt(90)
            day += when (random.nextInt(100)) {
                in 0..74 -> 0
                in 75..95 -> 1
                in 96..98 -> 3 + random.nextInt(8)
                else -> 31 + random.nextInt(10)
            }
            val local = day + 20_000
            return when (random.nextInt(100)) {
                in 0..64 -> commit(local)
                in 65..69 -> undoable.takeLast(3).randomOrNull(random)?.let { (r, befores) ->
                    undoable.remove(r to befores)
                    Undo(r.seq, minute, day, local, r, befores)
                }
                in 70..74 -> known.random(random).let { Pin(minute, day, Code(Kinds.FULL, it.second.replace(" ", "")), it.first, it.second, random.nextInt(3) > 0) }
                in 75..78 -> Forget(minute, day, known.random(random).first, older = random.nextBoolean())
                79 -> PhraseForget(minute, phrases.random(random))
                in 80..81 -> NoPredict(minute, known.random(random).first, known.random(random).first, random.nextBoolean())
                in 82..89 -> imports(local)
                in 90..91 -> if (batch > 0) ImportUndo(1 + random.nextInt(batch)) else commit(local)
                else -> absorbed(local)
            }
        }

        private fun commit(local: Int): Commit {
            val rows = List(1 + random.nextInt(3)) {
                val sentence = random.nextInt(4) == 0
                val words = when {
                    sentence -> sentences.random(random)
                    random.nextInt(3) == 0 -> combos.random(random).let { Words.of(it.first, it.second) }
                    else -> words()
                }
                var flags = if (sentence) Row.WHOLE else listOf(Row.PICK, Row.WHOLE, Row.WHOLE, Row.WORD, Row.WHOLE or Row.WORD)[random.nextInt(5)]
                if (random.nextInt(10) < 3) flags = flags or Row.CORRECTED
                val origin = listOf(Row.DICTIONARY, Row.ADDED, Row.IMPORTED, Row.NONE, Row.NONE, Row.NONE)[random.nextInt(6)]
                val prev = if (random.nextBoolean()) "" else known.random(random).first
                Row(flags, Code(Kinds.FULL, words.reading.replace(" ", "")), prev, words, if (random.nextBoolean()) Row.HOW_FIRST else Row.HOW_PICKED, origin, "")
            }
            val continued = if (random.nextInt(5) == 0) phrases.random(random) else ""
            return Commit(seq++, minute, day, local, 0, rows, emptyList(), continued)
        }

        private fun imports(local: Int): LearnRecord {
            // one batch's words written as records of their own, each applied as it comes
            val id = ++batch
            val words = List(1 + random.nextInt(5)) { (known + longs + combos).random(random) }
            val all = listOf(ImportBatch(id, "list-$id.txt", local, words.size)) + words.mapIndexed { i, w -> Imported(id, i, w.first, w.second) }
            for (r in all.dropLast(1)) {
                state.apply(r)
                records += r
            }
            return all.last()
        }

        private fun absorbed(local: Int): Absorbed {
            fun row(): LearnRecord {
                val w = (known + combos).random(random)
                return when (random.nextInt(2)) {
                    0 -> MineRow(w.first, Mine(w.second, Mine.CONVERTED, day, seq + 3, day, local, seq + 3))
                    else -> WordUseRow(w.first, w.second, DayCounts.of(day to 1 + random.nextInt(3)))
                }
            }
            return Absorbed(minute, List(1 + random.nextInt(3)) { row() }, List(random.nextInt(2)) { row() }, false)
        }
    }

    internal companion object {
        const val SEED = 20261202
        const val DATA = "fixture.data"
        const val MERGED = "merged.ymd"
        const val CASES = 6
    }
}

/**
 * What the user model and the decoder over it make of a learning log and a script, in lines `youmo-engine`'s user
 * dump writes too. A line `#input` (a tab and `prev2,prev` as texts, each the first of its ids) is decoded as
 * `DecodeDump` writes it, then the long sentences it reads the start of (`C`). A line starting with `@` is echoed:
 * `@apply <n>` applies the log's next records and their changes; `@attach` makes the model anew from the state;
 * `@settle`, `@rebuild`; `@list`, `@unlist`, `@hand`, `@unhand`, `@block`, `@unblock` with `<text> <pin'yin>`, their
 * answer after `=`; `@scored <text> <pin'yin> <score> <layer>`; `@held <characters>` or `-`; `@prior <spec>` or `-`;
 * `@shuangpin <scheme>` or `-`; `@probe <text>:<pin'yin>,...` the words `@state` looks at; `@after <text>` the
 * phrases going on from it (`P`); `@state` the model's counts, words and lists.
 */
internal object UserDump {

    fun script(expected: String): Sequence<String> = expected.lineSequence().filter { it.startsWith('#') || it.startsWith('@') }

    fun dictionaryWords(data: PinyinData): List<Pair<String, IntArray>> {
        val out = ArrayList<Pair<String, IntArray>>()
        val d = data.dictionary
        fun walk(node: Int, path: IntArray) {
            for (i in 0 until d.wordCount(node)) out += data.vocabulary.word(d.word(node, i)) to path
            if (path.size >= 4) return
            val first = d.firstChild(node)
            for (c in first until first + d.childCount(node)) walk(c, path + d.syllable(c))
        }
        walk(d.root, IntArray(0))
        return out.filter { (_, s) -> s.all { Syllables.spelling(it).all { c -> c in 'a'..'z' } } }
    }

    private class Session(val data: PinyinData, val merged: DictionaryFile?, log: ByteArray) {
        val records = ArrayList<LearnRecord>()
        var next = 0
        val state = LearnState()
        var user = model()
        var habits = HabitCounts(user)
        var held: String? = null
        var prior: String? = null
        var shuangpin: String? = null
        var probes: List<String> = emptyList()

        init {
            val reader = LearnRecords.Reader()
            LearnRecords.FORMAT.read(log) { type, input -> reader.decode(type, input)?.let(records::add) }
        }

        fun model() = UserModel(data.dictionary, data.vocabulary, data.wordIndex, merged)

        fun attach() {
            user = model()
            held?.let { chars -> user.held = HeldWords.of(CharGate.of { it in chars.codePoints().toArray() }, data.vocabulary) }
            habits = HabitCounts(user)
            habits.attach(state)
        }
    }

    fun run(data: PinyinData, merged: DictionaryFile?, log: ByteArray, script: Sequence<String>, out: Appendable) {
        val s = Session(data, merged, log)
        for (line in script.filter(String::isNotEmpty)) {
            if (line.startsWith('@')) {
                out.append(line).append('\n')
                set(s, line.substring(1), out)
            } else {
                decode(s, line.substring(1), out)
            }
        }
    }

    private fun entry(text: String, reading: String): Entry? =
        reading.split('\'').map(Syllables::id).takeIf { s -> text.isNotEmpty() && s.none { it < 0 } }?.let { Entry(text, it.toIntArray()) }

    private fun set(s: Session, directive: String, out: Appendable) {
        val args = directive.split(' ')
        if (edit(s, args, out)) return
        when (args[0]) {
            "apply" -> {
                repeat(args[1].toInt()) { if (s.next < s.records.size) s.state.apply(s.records[s.next++]) }
                s.habits.apply(s.state, s.state.takeChanges())
            }
            "attach" -> s.attach()
            "settle" -> s.habits.settle(s.state)
            "rebuild" -> s.habits.rebuild(s.state)
            "held" -> {
                s.held = args[1].takeIf { it != "-" }
                s.user.held = s.held?.let { chars -> HeldWords.of(CharGate.of { it in chars.codePoints().toArray() }, s.data.vocabulary) } ?: HeldWords.NONE
            }
            "prior" -> s.prior = args[1].takeIf { it != "-" }
            "shuangpin" -> s.shuangpin = args[1].takeIf { it != "-" }
            "probe" -> s.probes = args[1].split(',')
            "after" -> after(s, args[1], out)
            "state" -> state(s, out)
            else -> error("no directive $directive")
        }
    }

    // the words listed, blocked and their undoing, as the lists and settings do them
    private fun edit(s: Session, args: List<String>, out: Appendable): Boolean {
        val e by lazy { entry(args[1], args[2])!! }
        when (args[0]) {
            "list" -> out.append("=${s.user.list(e)}\n")
            "unlist" -> s.user.unlist(e)
            "hand" -> out.append("=${s.user.listByHand(e)}\n")
            "unhand" -> s.user.unlistByHand(e)
            "block" -> out.append("=${s.user.block(e)}\n")
            "unblock" -> s.user.unblock(e)
            "scored" -> out.append("=${s.user.list(e, args[3].toFloat(), args[4].toInt())}\n")
            else -> return false
        }
        return true
    }

    private fun after(s: Session, before: String, out: Appendable) {
        val starts = IntArray(before.length) { it }.filter { !Character.isLowSurrogate(before[it]) }.toIntArray()
        val last = before.substring(before.offsetByCodePoints(before.length, -1))
        for (f in s.user.continuationsAfter(before, starts, last)) out.append("P\t${f.whole}\t${f.rest}\t${f.count}\n")
    }

    private fun idOf(user: UserModel, text: String): Int = if (text.isEmpty()) NO_WORD else user.idsOfText(text).firstOrNull() ?: NO_WORD

    private fun decode(s: Session, line: String, out: Appendable) {
        val fields = line.split('\t')
        val context = fields.getOrNull(1)?.split(',')
        val prev2 = context?.let { idOf(s.user, it[0]) } ?: NO_WORD
        val prev = context?.let { idOf(s.user, it[1]) } ?: NO_WORD
        val segmenter: Segmenter = s.shuangpin?.let { ShuangpinSegmenter(ShuangpinScheme.ZIRANMA) } ?: PinyinSegmenter()
        val prior = s.prior?.let { LayerPrior.parse(s.data.layers, it, extra = s.user) }
        val use = LearningUse.DEFAULT
        val decoder = PinyinDecoder(
            s.data.dictionary,
            s.data.vocabulary,
            use.scorer(s.data.model, s.user, prior),
            user = s.user,
            wholeFirst = segmenter.typesLetters,
            whole = use.whole(s.data.model, s.user, prior),
            uncounted = use.uncounted(s.data.model, s.user, prior),
        )
        val graph = segmenter.segment(fields[0], null, null)
        DecodeDump.write(out, line, decoder.decode(graph, prev2, prev))
        s.user.completions(graph, 3).forEachIndexed { i, c ->
            out.append("C\t$i\t${c.entry.text}\t${c.entry.apostrophed()}\t${b(c.mine)}\t${bits(c.count)}\t${c.id}\n")
        }
    }

    private fun b(v: Boolean) = if (v) "1" else "0"

    private fun bits(f: Float) = "%08x".format(java.lang.Float.floatToRawIntBits(f))

    private fun shown(e: Entry?) = e?.let { "${it.text}:${it.apostrophed()}" } ?: "-"

    private fun state(s: Session, out: Appendable) {
        val u = s.user
        out.append("N\t${u.size}\t${bits(u.total)}\t${u.idsChanged}\t${u.changes}\t${u.listings}\n")
        val counts = ArrayList<String>()
        u.forEachCount({ e, c -> counts += "U\t${shown(e)}\t${bits(c)}" }, { a, b, c -> counts += "B\t${shown(a)}\t${shown(b)}\t${bits(c)}" })
        counts.sorted().forEach { out.append(it).append('\n') }
        val texts = sortedSetOf<String>()
        for (probe in s.probes) {
            val (text, reading) = probe.split(':')
            texts += text
            val e = entry(text, reading) ?: continue
            out.append("E\t$probe\t${u.origin(e)}\t${b(u.isImported(e))}\t${b(u.knows(e))}")
            val id = u.known(e)
            if (id != NO_WORD) out.append("\t").append(word(u, s.data.vocabulary, id))
            out.append('\n')
        }
        val ids = sortedSetOf<Int>()
        for (t in texts) {
            val of = u.idsOfText(t)
            ids += of
            out.append("T\t$t\t${of.joinToString(",")}\t${b(u.knowsText(t))}\t${b(u.blocksText(t))}\t${b(u.typed(t))}\t${b(u.hasText(t))}")
            out.append("\t${u.entriesOf(t).map(::shown).sorted().joinToString(",")}\t${shown(u.newEntryOf(t))}\t${shown(u.importedEntryOf(t))}\n")
        }
        for (id in ids) {
            val after = sortedSetOf<Int>().also { set -> u.forEachAfter(id) { set += it } }
            val predicted = sortedMapOf<Int, Float>().also { map -> u.forEachPredicted(id) { w, c -> map[w] = c } }
            out.append("A\t$id\t${after.joinToString(",") { "$it:${bits(u.probability(id, it))}:${bits(u.decoderProbability(id, it))}" }}")
            out.append("\t${predicted.entries.joinToString(",") { "${it.key}:${bits(it.value)}" }}\n")
        }
        out.append("O\t${u.ownWords().map { "${shown(it.first)}=${bits(it.second)}" }.sorted().joinToString(",")}\n")
        out.append("L\t${u.listedTexts().sorted().joinToString(",")}\n")
        out.append("X\t${u.ownTexts().sorted().joinToString(",")}\n")
        out.append("Y\t${(0 until s.data.dictionary.nodeCount).filter(u::typedBelow).joinToString(",")}\n")
    }

    private fun word(u: UserModel, vocabulary: Vocabulary, id: Int): String = listOf(
        id, bits(u.count(id)), b(u.chosen(id)), b(u.owns(id)), b(u.addedByHand(id)), b(u.blockedAnyhow(id)), u.modelWord(id), u.layerOf(id),
        bits(u.score(id)), bits(u.mergedScore(id)), b(u.startOnly(id)), b(u.typed(id)), if (id < vocabulary.size) vocabulary.word(id) else u.text(id), u.reading(id)?.let(Syllables::apostrophed) ?: "-",
    ).joinToString("\t")
}
