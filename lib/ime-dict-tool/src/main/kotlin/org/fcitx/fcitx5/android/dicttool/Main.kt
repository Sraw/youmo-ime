/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Formatter
import java.util.zip.GZIPInputStream
import java.util.zip.GZIPOutputStream
import kotlin.system.exitProcess

/** A command as [runCli] knows it: its [synopsis] lists the flags it takes (bracketed: optional; each takes a value). */
private class Command(val synopsis: String, about: String, val inputs: IntRange = 1..Int.MAX_VALUE, val action: (Options, Appendable) -> Unit) {
    val name = synopsis.substringBefore(' ')
    val about = about.trimIndent()
    private val words = synopsis.split(' ')
    val required = words.filter { it.startsWith('-') }.toSet()
    val flags = required + words.filter { it.startsWith("[-") }.map { it.removePrefix("[") }
}

private val COMMANDS = listOf(
    Command(
        "mix -o <out.arpa> --lm <lm.arpa> [--weight <w>] [--cutoffs <bigram>,<trigram>] <corpus>...",
        """
            mix a model with n-grams counted in chat:
            conversations a JSON array a line (.jsonl.gz),
            or the chat-like pages of shards (.parquet),
            FineWeb-2's or a CommonCrawl crawl's alike;
            a word pack's words (.words) join the model's
        """,
        action = ::mix,
    ),
    Command(
        "words -o <runs.tsv> --known <known.txt> [--min-count <n>] [--sketch-bits <n>] <shard.parquet>...",
        """
            the runs the pages use, those of <known.txt>
            (youmo-dict's `known`) marked: its `surprise`
            fills in the last column (NewWords); --sketch-bits as clean's, though
            it keeps a sketch for each length, 2 to 4:
            three times the memory, up to 12 GB at 30
        """,
        action = ::words,
    ),
    Command(
        "cc -o <out dir> --crawl <CC-MAIN-...> [--from <n>] --files <n> [--base <url>]",
        """
            the Chinese pages of a CommonCrawl crawl's WET files,
            a shard of 100 files each (CommonCrawl)
        """,
        inputs = 0..0,
    ) { options, out ->
        options.crawl.let { CommonCrawl.extract(it.name!!, it.from, it.files!!, File(options.output!!), it.base) { line -> out.appendLine(line) } }
    },
    Command(
        "clean -o <out dir> [--sketch-bits <n>] <shard.parquet>...",
        """
            the shards without their boilerplate and spam,
            a shard each, of the same name (PageCleaner); a
            bit more a doubling of the lines past one crawl's
        """,
        action = ::clean,
    ),
    Command(
        "examples -o <out.tsv> --only <words.txt> [--per-word <n>] <shard.parquet>...",
        "sentences of the pages that use each word (Examples)",
        action = ::examples,
    ),
    Command(
        "english-lm -o <out.arpa> [--known <en_dict.fscd>] [--vocabulary <n>] [--tokens <n>] [--cutoffs <bigram>,<trigram>] <shard.parquet>...",
        """
            the English model: the words of FineWeb's pages
            and their n-grams, Kneser-Ney (EnglishVocabulary)
        """,
        action = ::englishLm,
    ),
    Command(
        "prune -o <out.arpa> --lm <lm.arpa> --threshold <t> [--start-prob <p>]",
        """
            the model less the n-grams that tell it less than t
            in relative entropy (Pruner, SRILM's -prune); p how
            often a word is its sentence's first, the one after
            <s>: measured on English, 1/14, if not given
        """,
        0..0,
        ::prune,
    ),
    Command(
        "text -o <out.jsonl.gz> <shard.parquet>...",
        """
            the chat-like pages as mix takes them, a JSON array
            of a page's lines a line: an evaluation set's source
        """,
        action = ::text,
    ),
)

val USAGE: String = COMMANDS.withIndex().joinToString("\n") { (i, command) ->
    val head = (if (i == 0) "usage: " else " ".repeat("usage: ".length)) + command.synopsis
    val about = command.about.lines()
    val indent = " ".repeat(ABOUT_COLUMN)
    val lines = if (head.length + 2 <= ABOUT_COLUMN) listOf(head.padEnd(ABOUT_COLUMN) + about[0]) else listOf(head, indent + about[0])
    (lines + about.drop(1).map { indent + it }).joinToString("\n")
}

private const val ABOUT_COLUMN = 54

fun main(args: Array<String>) {
    exitProcess(runCli(args, System.out, System.err))
}

/** @return the process exit code: 0, 1 for bad input data, 2 for a usage error */
fun runCli(args: Array<String>, out: Appendable, err: Appendable): Int {
    val command = COMMANDS.find { it.name == args.firstOrNull() }
    val options = command?.let { Options.parse(it, args.drop(1)) }
    return try {
        if (command == null || options == null) {
            err.appendLine(USAGE)
            return 2
        }
        command.action(options, out)
        0
    } catch (e: SourceException) {
        err.appendLine(e.message)
        1
    } catch (e: IOException) {
        err.appendLine(e.toString())
        1
    } catch (e: IllegalArgumentException) {
        // an inconsistency only visible once everything is read (a duplicate n-gram, no <unk>), or a path WebText refuses
        err.appendLine(e.message)
        1
    }
}

private class Options(
    val output: String?,
    val lm: String?,
    val inputs: List<String>,
    val weight: Double,
    val cutoffs: Pair<Int, Int>,
    /** `words`: how often a run must occur to be written. */
    val minCount: Int,
    /** `examples`: a file of the words (the first field of each line). */
    val only: String?,
    val perWord: Int,
    /** `clean`: the line sketch's width; `words`: the widest of its run sketches. */
    val sketchBits: Int,
    val vocabulary: Int,
    val tokens: Long,
    /** `words`: the words the data has; `english-lm`: a spell dictionary (fcitx's .fscd) whose words are none of the pages' slips. */
    val known: String?,
    /** `prune`: the least relative entropy an n-gram must be worth to stay. */
    val threshold: Double,
    /** `prune`: how often a word is the first of its sentence, the likelihood of `<s>` as a context. */
    val startProb: Double,
    val crawl: Crawl,
) {
    class Crawl(val name: String?, val from: Int, val files: Int?, val base: String) {
        companion object {
            fun parse(values: Map<String, String>): Crawl? = Crawl(
                name = values["--crawl"],
                from = values["--from"]?.let { it.toIntOrNull()?.takeIf { n -> n >= 0 } ?: return null } ?: 0,
                files = values["--files"]?.let { it.toIntOrNull()?.takeIf { n -> n >= 1 } ?: return null },
                base = values["--base"] ?: CommonCrawl.BASE,
            )
        }
    }

    companion object {
        // measured best with FineWeb-2's chat-like pages over the written and chat evaluation sets (dev/ENGINE-DESIGN.md)
        const val WEIGHT = 0.6
        val CUTOFFS = 2 to 2
        const val MIN_COUNT = 50

        const val MAX_SKETCH_BITS = 30

        // Gboard's own lists are of this order; what the pages have past it is mostly names and slips
        const val VOCABULARY = 200_000

        // how often a word starts its sentence (lib/ime-eval/data/english.txt)
        const val START_PROB = 1.0 / 14

        private val FLAGS = COMMANDS.flatMapTo(HashSet()) { it.flags }

        private fun <T : Any> Map<String, String>.read(flag: String, default: T, value: (String) -> T?): T? =
            this[flag]?.let(value) ?: default.takeIf { flag !in this }

        private fun Map<String, String>.count(flag: String, default: Int, range: IntRange): Int? =
            read(flag, default) { it.toIntOrNull()?.takeIf { n -> n in range } }

        // a trigram's context must be a bigram kept (Mixer); every field a number, 2,x,3 no 2,3
        private fun cutoffsOf(value: String): Pair<Int, Int>? {
            val n = value.split(',').map { it.toIntOrNull() ?: return null }
            return n.takeIf { it.size == 2 && it[0] in 1..it[1] }?.let { it[0] to it[1] }
        }

        /** [args] as [command]'s flag values and inputs; null for a flag it does not take, a missing or repeated one, or the wrong number of inputs. */
        private fun split(command: Command, args: List<String>): Pair<Map<String, String>, List<String>>? {
            val values = HashMap<String, String>()
            val inputs = ArrayList<String>()
            var i = 0
            while (i < args.size) {
                val arg = args[i]
                when {
                    arg in command.flags -> {
                        // `-o --lm x` names no output --lm
                        val value = args.getOrNull(++i)?.takeIf { it !in FLAGS } ?: return null
                        if (values.put(arg, value) != null) return null
                    }
                    // a flag of another command or of none, which a path taken for an input would hide
                    arg.startsWith('-') -> return null
                    else -> inputs += arg
                }
                i++
            }
            if (!values.keys.containsAll(command.required) || inputs.size !in command.inputs) return null
            return values to inputs
        }

        fun parse(command: Command, args: List<String>): Options? {
            val (values, inputs) = split(command, args) ?: return null
            return Options(
                output = values["-o"],
                lm = values["--lm"],
                inputs = inputs,
                weight = values.read("--weight", WEIGHT) { it.toDoubleOrNull()?.takeIf { w -> w in 0.0..1.0 } } ?: return null,
                cutoffs = values.read("--cutoffs", CUTOFFS, ::cutoffsOf) ?: return null,
                minCount = values.count("--min-count", MIN_COUNT, 1..Int.MAX_VALUE) ?: return null,
                only = values["--only"],
                perWord = values.count("--per-word", Examples.PER_WORD, 1..Int.MAX_VALUE) ?: return null,
                crawl = Crawl.parse(values) ?: return null,
                // past 30 the cells would not fit an array
                sketchBits = values.count("--sketch-bits", NewWords.SKETCH_BITS, NewWords.MIN_SKETCH_BITS..MAX_SKETCH_BITS) ?: return null,
                // the start's id must fit an n-gram key too (EnglishCounts)
                vocabulary = values.count("--vocabulary", VOCABULARY, 1 until NgramKey.MAX_WORDS - 2) ?: return null,
                tokens = values.read("--tokens", Long.MAX_VALUE) { it.toLongOrNull()?.takeIf { n -> n >= 1 } } ?: return null,
                known = values["--known"],
                threshold = values.read("--threshold", 0.0) { it.toDoubleOrNull()?.takeIf { t -> t >= 0 && t.isFinite() } } ?: return null,
                // what Pruner takes: a bad value is a usage error, not its exception
                startProb = values.read("--start-prob", START_PROB) { it.toDoubleOrNull()?.takeIf { p -> p > 0 && p < 1 } } ?: return null,
            )
        }
    }
}

private fun wordList(file: File): LinkedHashSet<String> = file.useLines { lines ->
    lines.map { it.substringBefore('\t').trim() }.filter { it.isNotEmpty() && !it.startsWith('#') }.toCollection(LinkedHashSet())
}

/** Each chat-like page's texts as a JSON array of strings, a line a page, gzipped (for the eval-set tools). */
private fun text(options: Options, out: Appendable) {
    var pages = 0
    GZIPOutputStream(File(options.output!!).outputStream().buffered()).bufferedWriter().use { w ->
        options.inputs.forEach { shard ->
            WebText.read(File(shard)) { page, _ ->
                w.write(JsonStrings.format(page))
                w.write("\n")
                pages++
            }
        }
    }
    out.appendLine("text: $pages pages")
}

private fun examples(options: Options, out: Appendable) {
    val words = wordList(File(options.only!!))
    val examples = Examples(words, options.perWord)
    var pages = 0L
    options.inputs.forEach { shard -> WebText.pages(File(shard)) { examples.page(it.text); pages++ } }
    val found = examples.sentences()
    File(options.output!!).bufferedWriter().use { w ->
        for (word in words) {
            val sentences = found[word] ?: continue
            w.write(word)
            for (s in sentences) w.write("\t" + s.replace('\t', ' '))
            w.write("\n")
        }
    }
    out.appendLine("examples: ${found.size} of ${words.size} words found in $pages pages")
}

/** Each shard without boilerplate and spam, into the output directory: all shards' lines are counted first, as a menu repeats across shards. */
private fun clean(options: Options, out: Appendable) {
    val dir = File(options.output!!)
    val shards = options.inputs.map(::File)
    // written in place, a raw shard is gone, and a run stopped halfway leaves raw and clean mixed
    require(shards.none { it.canonicalFile.parentFile == dir.canonicalFile }) { "$dir holds the shards: each would be overwritten" }
    if (!dir.isDirectory && !dir.mkdirs()) throw IOException("cannot make $dir")
    require(shards.map { it.name }.toSet().size == shards.size) { "two shards of one name: one would overwrite the other" }
    val cleaner = PageCleaner(options.sketchBits)
    var pages = 0L
    shards.forEach { shard -> WebText.pages(shard) { cleaner.count(it.text); pages++ } }
    var kept = 0L
    var han = 0L
    for (shard in shards) {
        val clean = ArrayList<WebText.Page>()
        WebText.pages(shard) { page -> cleaner.clean(page.text)?.let { clean += WebText.Page(page.url, it, page.date) } }
        WebText.write(File(dir, shard.name), clean)
        kept += clean.size
        han += clean.sumOf { page -> page.text.count(TextChars::isHan) }
        out.appendLine("${shard.name}: ${clean.size} pages kept")
    }
    out.appendLine("clean: $kept of $pages pages kept, $han Han characters")
}

/** The runs of Han characters the pages use, a [CandidateRow] line each, their surprise left for youmo-dict. */
private fun words(options: Options, out: Appendable) {
    val known = File(options.known!!).readLines().toHashSet()
    val finder = NewWords(known, options.minCount, sketchBits = options.sketchBits)
    val shards = options.inputs.map(::File)
    var pages = 0
    while (!finder.done) {
        pages = 0
        for (shard in shards) {
            // every simplified page, not only the chat-like: new words are in the news too
            WebText.read(shard, chatOnly = false) { page, date ->
                page.forEach { finder.add(it, date) }
                pages++
            }
        }
        out.appendLine("pass ${finder.pass}: $pages pages")
        finder.nextPass()
    }
    var all = 0
    var unknown = 0
    File(options.output!!).bufferedWriter().use { w ->
        formatting(w) { formatter ->
            w.write(CandidateRow.HEADER + "\n")
            w.write("# chars\t${finder.chars}\n")
            finder.candidates { c ->
                CandidateRow(c.text, c.count, c.year, c.pmi, c.leftEntropy, c.rightEntropy, surprise = 0.0, c.known).writeTo(formatter)
                all++
                if (!c.known) unknown++
            }
        }
    }
    out.appendLine("words: $all runs of at least ${options.minCount}, $unknown of them not in the data")
}

/** A line of `words`'s output, as youmo-dict's `surprise` and `pack` read it; lexicon/tools/batches.py reads it by [HEADER]'s names too, so a column moved misleads neither. */
private class CandidateRow(
    val text: String,
    val count: Int,
    val year: Int,
    val pmi: Double,
    val leftEntropy: Double,
    val rightEntropy: Double,
    val surprise: Double,
    val known: Boolean,
) {
    fun writeTo(formatter: Formatter) {
        formatter.format("%s\t%d\t%d\t%.3f\t%.3f\t%.3f\t%.3f\t%d\n", text, count, year, pmi, leftEntropy, rightEntropy, surprise, if (known) 1 else 0)
    }

    companion object {
        const val HEADER = "# text\tcount\tyear\tpmi\tleft_entropy\tright_entropy\tsurprise\tknown"
    }
}

private fun mix(options: Options, out: Appendable) {
    val lm = options.lm!!
    var base = File(lm).bufferedReader().use { ArpaModel.read(it, lm) }
    out.appendLine("model: ${base.size} / ${base.bigrams.size} / ${base.trigrams.size} n-grams")
    // a pack's words join the vocabulary, or a curated word the model lacks would never have a context
    val (packFiles, corpora) = options.inputs.partition { it.endsWith(PACK_SUFFIX) }
    if (packFiles.isNotEmpty()) {
        val words = packFiles.flatMap { path ->
            File(path).useLines { packWords(it, path) }
        }
        val before = base.size
        base = base.withUnigrams(words)
        out.appendLine("packs: ${words.size} words, ${base.size - before} of them new to the model")
    }
    val counts = ChatCounts(base)
    var documents = 0
    for (corpus in corpora) {
        if (corpus.endsWith(".parquet")) {
            // a CommonCrawl crawl's shards as FineWeb-2's: the chat-like pages alone
            WebText.read(File(corpus)) { page, _ ->
                page.forEach(counts::add)
                documents++
            }
        } else {
            GZIPInputStream(File(corpus).inputStream().buffered()).bufferedReader().use { r ->
                r.forEachNumberedLine(corpus) { line, _ ->
                    if (line.isBlank()) return@forEachNumberedLine
                    JsonStrings.parse(line).forEach(counts::add)
                    documents++
                }
            }
        }
    }
    out.appendLine("chat: $documents documents, ${counts.tokens} words, ${counts.bigrams.size} bigrams, ${counts.trigrams.size} trigrams")
    val (minBigram, minTrigram) = options.cutoffs
    val mixed = Mixer(base, counts, KneserNey(counts), options.weight, minBigram, minTrigram).mix()
    out.appendLine("mixed: ${mixed.size} / ${mixed.bigrams.size} / ${mixed.trigrams.size} n-grams")
    File(options.output!!).bufferedWriter().use { mixed.write(it) }
    out.appendLine("wrote ${options.output}: ${File(options.output).length()} bytes")
}

private const val PACK_SUFFIX = ".words"

/** The words of a pack youmo-dict's `pack` made, with their log10 probabilities. */
internal fun packWords(lines: Sequence<String>, source: String): List<Pair<String, Double>> {
    val words = ArrayList<Pair<String, Double>>()
    lines.forEachIndexed { i, line ->
        if (i == 0 && line.trimEnd() != PACK_HEADER) throw SourceException(source, 1, "not a word pack: expected \"$PACK_HEADER\"")
        if (line.isBlank() || line.startsWith('#')) return@forEachIndexed
        val f = line.fields()
        val score = f.getOrNull(2)?.toFloatOrNull()?.takeIf { f.size == 3 && it <= 0f } ?: throw SourceException(source, i + 1, "expected \"word pin'yin log10P\"")
        words += f[0] to score.toDouble()
    }
    return words
}

private const val PACK_HEADER = "# youmo words 1"

/** The words of fcitx's spell dictionary (`en_dict.fscd`): `FSCD0000`, the count, then per word a little-endian 16-bit weight and the word, 0-ended. */
internal fun spellWords(bytes: ByteArray): List<String> {
    val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    val magic = "FSCD0000"
    require(bytes.size >= magic.length + Int.SIZE_BYTES && String(bytes, 0, magic.length, Charsets.US_ASCII) == magic) { "not a spell dictionary" }
    b.position(magic.length)
    val count = b.int
    // a broken file's count can exceed anything it holds: a word takes three bytes at least
    val words = ArrayList<String>(count.coerceIn(0, bytes.size / MIN_SPELL_ENTRY))
    while (words.size < count && b.remaining() > Short.SIZE_BYTES) {
        b.short
        val start = b.position()
        while (b.hasRemaining() && b.get() != 0.toByte()) Unit
        val end = b.position() - if (bytes[b.position() - 1] == 0.toByte()) 1 else 0
        if (end > start) words += String(bytes, start, end - start, Charsets.UTF_8)
    }
    return words
}

private const val MIN_SPELL_ENTRY = 3

private fun englishLm(options: Options, out: Appendable) {
    val shards = options.inputs.map(::File)
    val vocabulary = EnglishVocabulary()
    readEnglish(shards, options.tokens, vocabulary::add)
    // fcitx's spell dictionary, which the app has had: its words are no slips
    val known = options.known?.let { path ->
        spellWords(File(path).readBytes()).mapTo(HashSet(), EnglishVocabulary::key)
    }.orEmpty()
    val words = vocabulary.words(options.vocabulary, known)
    out.appendLine("pass one: ${vocabulary.spellings} spellings, ${words.list.size} words, ${words.slips.size} slips, ${words.exempted} under a tenth of their group's commonest")
    File(options.output!! + ".slips").printWriter().use { w -> words.slips.toSortedMap().forEach { (slip, of) -> w.println("$slip\t$of") } }
    val counts = EnglishCounts(words, vocabulary.tokens)
    readEnglish(shards, options.tokens, counts::add)
    out.appendLine("pass two: ${counts.tokens} words, ${counts.bigrams.size} bigrams, ${counts.trigrams.size} trigrams")
    // no model to mix with: Kneser-Ney alone, its n-grams cut off and backoff weights worked out
    val n = words.list.size
    val none = ArpaModel(words.list, DoubleArray(n) { NO_PROB }, DoubleArray(n), LongIndex(), DoubleColumn(), DoubleColumn(), LongIndex(), DoubleColumn())
    val (minBigram, minTrigram) = options.cutoffs
    val model = Mixer(none, counts, KneserNey(counts), 0.0, minBigram, minTrigram).mix()
    out.appendLine("model: ${model.size} / ${model.bigrams.size} / ${model.trigrams.size} n-grams")
    File(options.output!!).bufferedWriter().use { model.write(it) }
    out.appendLine("wrote ${options.output}: ${File(options.output).length()} bytes")
}

// the empty model's log10 for every word: the mix at weight 0 is then Kneser-Ney's whole
private const val NO_PROB = Double.NEGATIVE_INFINITY

private fun readEnglish(shards: List<File>, tokens: Long, run: (List<String>, Boolean) -> Unit) {
    var read = 0L
    try {
        for (shard in shards) {
            WebText.pages(shard) { page ->
                EnglishText.runs(page.text) { words, sentence ->
                    run(words, sentence)
                    read += words.size
                }
                if (read >= tokens) throw Enough()
            }
        }
    } catch (_: Enough) {
    }
}

private class Enough : RuntimeException(null, null, false, false)

private fun prune(options: Options, out: Appendable) {
    val lm = options.lm!!
    val model = File(lm).bufferedReader().use { ArpaModel.read(it, lm) }
    out.appendLine("model: ${model.size} / ${model.bigrams.size} / ${model.trigrams.size} n-grams")
    val start = model.words.indexOf(EnglishText.START)
    require(start >= 0) { "no ${EnglishText.START} in $lm" }
    val pruned = Pruner(model, options.threshold, start, options.startProb).prune()
    out.appendLine("pruned: ${pruned.size} / ${pruned.bigrams.size} / ${pruned.trigrams.size} n-grams")
    File(options.output!!).bufferedWriter().use { pruned.write(it) }
    out.appendLine("wrote ${options.output}: ${File(options.output).length()} bytes")
}
