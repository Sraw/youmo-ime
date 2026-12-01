/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/**
 * The polish tagger's labels, following voice-eval's `tags.py` character for character: per code point an op
 * (keep, delete, or one of [ops]), an after mark ([afters]) and a number class ([nums]), in the model's
 * `polish-tagger.json` order. Adjacent characters of one class form a number ([ChineseNumbers.written]).
 */
class VoicePolishTags(val ops: List<String>, val afters: List<String>, val nums: List<String>) {

    private val kinds = nums.map(ChineseNumbers.Kind::of)

    init {
        require(ops.getOrNull(KEEP) == "keep" && ops.getOrNull(DEL) == "del") { "ops start keep, del: $ops" }
        require(afters.firstOrNull() == "") { "afters start with nothing: $afters" }
        require(kinds.firstOrNull() == ChineseNumbers.Kind.NONE) { "nums start with none: $nums" }
    }

    /**
     * What the labels of normed [text] write. A deleted character is in no number, so a pause's 「，」 inside one
     * leaves it whole. [spaced] and [ascii] restore the space and ASCII mark English had (「Yes, I」). [marks]: written
     * after each character in place of [after]'s, the recognizer's own ([VoicePolishStream] without addMarks); with
     * [end], a talk's end it left unmarked takes the stop the labels put there.
     */
    fun apply(
        text: IntArray,
        op: IntArray,
        after: IntArray,
        spaced: BooleanArray? = null,
        num: IntArray? = null,
        ascii: BooleanArray? = null,
        marks: Array<String>? = null,
        end: Boolean = false,
    ): String {
        require(op.size == text.size && after.size == text.size) { "a label each: ${text.size}, ${op.size}, ${after.size}" }
        require(num == null || num.size == text.size) { "a number class each: ${text.size}, ${num?.size}" }
        val out = StringBuilder()
        val run = StringBuilder()
        val runKinds = ArrayList<ChineseNumbers.Kind>()
        fun flush() {
            if (run.isEmpty()) return
            // the class most of its characters have, the first of them on a tie
            val kind = runKinds.groupingBy { it }.eachCount().let { counts -> runKinds.maxBy { counts.getValue(it) } }
            out.append(ChineseNumbers.written(run.toString(), kind))
            run.clear()
            runKinds.clear()
        }
        for (i in text.indices) {
            val written = when (op[i]) {
                KEEP -> kept(text[i], run, out, ascii?.getOrNull(i) == true)
                DEL -> ""
                else -> ops[op[i]]
            }
            val kind = num?.let { kinds[it[i]] } ?: ChineseNumbers.Kind.NONE
            if (written.isNotEmpty()) {
                // an English letter or digit is no part of one (Windows11: the space before 11 kept)
                if (kind != ChineseNumbers.Kind.NONE && written !in NUMBER_BREAKS && written.codePointAt(0) >= ASCII) {
                    run.append(written)
                    runKinds += kind
                } else {
                    flush()
                    if (op[i] == KEEP && spaced?.getOrNull(i) == true && endsAWord(out)) out.append(' ')
                    out.append(written)
                }
            }
            val mark = markAfter(i, after, marks, op[i], out, run)
            if (mark.isNotEmpty()) {
                flush()
                out.append(mark)
            }
        }
        flush()
        endMark(end, marks, op, after, out)?.let(out::append)
        // a pause's mark before another mark goes; 「……」 is one mark inside
        return PAUSE_BEFORE_MARK.replace(out, "").replace("…", "……")
    }

    // Fun-ASR leaves some fluent talk unmarked, its end too: the labels' stop at the last characters, after a deleted
    // sound's too (「好的啊」)
    private fun endMark(end: Boolean, marks: Array<String>?, op: IntArray, after: IntArray, out: CharSequence): String? {
        if (!end || marks == null) return null
        val last = out.lastOrNull { !it.isWhitespace() } ?: return null
        if (last in RECOGNIZED_MARKS) return null
        for (i in op.indices.reversed()) {
            val mark = afters[after[i]]
            if (mark.isNotEmpty()) return mark.takeIf { it.first() in VoiceMarks.STOPS }?.let { englishEnd(it, out) }
            if (op[i] != DEL) return null
        }
        return null
    }

    // where a 。 was taken out: the labels' mark, after a closing quote Fun-ASR wrote before it (「“行”，」)
    private fun seamMark(own: String, labels: String) = if (own.all { it in CLOSING_QUOTES }) own + labels else own

    // English alone ends as English does (「see you tomorrow.」)
    private fun englishEnd(mark: String, out: CharSequence): String {
        val last = out.last { !it.isWhitespace() }
        if (last.code >= ASCII || !last.isLetter() || out.any { isHan(it.code) }) return mark
        val c = mark.first()
        return if (c == '。') "." else VoiceMarks.WIDE.indexOf(c).let { if (it < 0) mark else VoiceMarks.ASCII[it].toString() }
    }

    // a deleted sound's own mark would lead the text (「嗯，我」) or double another (「好。嗯，我」)
    private fun markAfter(i: Int, after: IntArray, marks: Array<String>?, op: Int, out: CharSequence, run: CharSequence): String {
        if (marks == null) return afters[after[i]]
        val mark = marks.getOrElse(i) { "" }.let { if (VoiceMarks.SEAM in it) seamMark(it.unseamed(), afters[after[i]]) else it }
        if (mark.isEmpty() || op != DEL || run.isNotEmpty()) return mark
        if (out.isEmpty()) return ""
        val last = out.last()
        if (last.toString() !in NUMBER_BREAKS) return mark
        // a stop after a pause ends the sentence in its place (「好，嗯。」 is 「好。」, PAUSE_BEFORE_MARK takes the ，)
        return if (last in VoiceMarks.PAUSE_BEFORE && mark.first() in VoiceMarks.STOPS) mark else ""
    }

    /**
     * Undoes, in place, what the model gets wrong: an English letter is always kept (its del took sorry's
     * second r as a stutter) and nothing is written after 。？！. Also, whatever the model: a Chinese number's
     * character ([NUMBER_CHARS]) or an ASCII digit is never deleted (the vocabulary reads 0 and 9 as <unk>), and
     * nothing inside an [IDIOMS] entry or one of [words] is a number, nor characters next to ASCII digits. Applied by
     * [VoicePolishStream], not in [apply] (which is tags.py to the letter). A deleted run of Chinese said once before
     * within [REPEAT_BACK] characters, not beside itself, is kept ([saidApart]), and a whole sentence said again
     * ([sentenceAgain]; [ends]: where one begins or ends, before each character of [lead] then [text] and at the end).
     * [lead]: the text before [text], so an idiom or a repeat cut by a window's start is found.
     */
    fun guarded(
        text: IntArray,
        op: IntArray,
        after: IntArray,
        num: IntArray? = null,
        lead: IntArray = IntArray(0),
        words: List<IntArray> = emptyList(),
        ends: BooleanArray? = null,
    ) {
        for (i in text.indices) {
            if (text[i] < 0x80 && Character.isLetter(text[i])) op[i] = KEEP
            if (text[i] in STOPS) after[i] = 0
            if (op[i] == DEL && (text[i] in NUMBER_CHARS || isDigit(text[i]))) op[i] = KEEP
        }
        keepRepeatsApart(text, op, lead, ends)
        if (num == null) return
        for (span in idioms(lead + text, IDIOM_CODES + words)) for (i in span) if (i >= lead.size) num[i - lead.size] = 0
        besideDigits(text, num, lead)
    }

    // the tagger deletes a word said again further on as a stutter (「可能有两三种可能吧」 lost its second 可能)
    private fun keepRepeatsApart(text: IntArray, op: IntArray, lead: IntArray, ends: BooleanArray?) {
        val all = lead + text
        var i = 0
        while (i < text.size) {
            if (op[i] != DEL) {
                i++
                continue
            }
            var j = i
            while (j < text.size && op[j] == DEL) j++
            if (saidApart(all, lead.size + i, lead.size + j)) op.fill(KEEP, i, j) else sentencesAgain(all, op, lead.size, i, j, ends)
            i = j
        }
    }

    // [from, to) of [all] is Chinese, no sound alone, written within REPEAT_BACK before it (a filler deleted both times
    // was not) with more than sounds between (「喜欢不喜欢」), and not beside a copy of itself: a run inside two copies side
    // by side (「我们我们」, 「平平台」, 「不能不能」 less one 不) is a stutter still, a word made of two (「妈妈」) is not
    private fun saidApart(all: IntArray, from: Int, to: Int): Boolean {
        val n = to - from
        if ((from until to).any { !isHan(all[it]) } || (from until to).all { all[it] in SOUNDS }) return false
        val earlier = (maxOf(0, from - REPEAT_BACK - n)..from - n - 1).any { s ->
            same(all, s, from, n) && (s + n until from).any { all[it] !in SOUNDS }
        }
        if (!earlier) return false
        if (from >= n && same(all, from - n, from, n)) return false
        if (to + n <= all.size && same(all, to, from, n)) return false
        for (p in 1..STUTTER_LONGEST) {
            for (s in maxOf(0, to - 2 * p)..from) {
                if (pairOver(all, s, p, from, to) && same(all, s, s + p, p)) return false
            }
        }
        return true
    }

    // a run over a sentence's end is judged a sentence at a time: 「好的。好的。好的。」 lost its last two as one run
    private fun sentencesAgain(all: IntArray, op: IntArray, lead: Int, from: Int, to: Int, ends: BooleanArray?) {
        if (ends == null) return
        var i = from
        while (i < to) {
            var j = i + 1
            while (j < to && !ends[lead + j]) j++
            if (sentenceAgain(all, lead + i, lead + j, ends)) op.fill(KEEP, i, j)
            i = j
        }
    }

    // 「发微信给我。发微信给我。」 is said twice, the tagger taking all or some of a copy (its 信); a word again across a
    // cut's stop (「手机。手机呢」) is the cut's overlap, no sentence of its own
    private fun sentenceAgain(all: IntArray, from: Int, to: Int, ends: BooleanArray): Boolean {
        if ((from until to).any { !isHan(all[it]) } || (from until to).all { all[it] in SOUNDS }) return false
        val start = (from downTo 0).firstOrNull { ends[it] } ?: return false
        val end = (to..all.size).firstOrNull { ends[it] } ?: return false
        val n = end - start
        if (n > SENTENCE_LONGEST) return false
        return (start >= n && ends[start - n] && same(all, start - n, start, n)) ||
            (end + n <= all.size && ends[end + n] && same(all, end, start, n))
    }

    // two copies of p from s that cover from..to and reach past it: a doubled word (妈妈) is not one said side by side
    private fun pairOver(all: IntArray, s: Int, p: Int, from: Int, to: Int): Boolean {
        val end = s + 2 * p
        return end <= all.size && to <= end && (s < from || end > to)
    }

    private fun same(all: IntArray, a: Int, b: Int, n: Int) = (0 until n).all { all[a + it] == all[b + it] }

    // digits the recognizer wrote stay as written and the characters next to them as said: 3十 is no 310
    private fun besideDigits(text: IntArray, num: IntArray, lead: IntArray) {
        for (i in -1 until text.size) {
            val digit = if (i < 0) lead.isNotEmpty() && isDigit(lead.last()) else isDigit(text[i])
            if (!digit) continue
            var j = i - 1
            while (j >= 0 && num[j] != 0 && !isDigit(text[j])) num[j--] = 0
            j = i + 1
            while (j < text.size && num[j] != 0 && !isDigit(text[j])) num[j++] = 0
        }
    }

    companion object {
        const val KEEP = 0
        const val DEL = 1

        // U+0085 too, which Python's \s takes and Kotlin's isWhitespace does not
        private const val DROPPED = "《》·\u0085"

        private const val ASCII = 0x80

        /** How far back a deleted run is looked for as said before ([guarded]). */
        const val REPEAT_BACK = 20

        // as long as a stream holds a copy unfrozen (under half its window): a longer one is judged as a stutter, as
        // two copies of it hardly fit one window and what froze while it was said cannot be undone
        const val SENTENCE_LONGEST = VoicePolishStream.WINDOW / 2 - 1

        private const val CLOSING_QUOTES = "”’\""

        // the longest part a stutter repeats side by side
        private const val STUTTER_LONGEST = 6

        // a sound alone is a filler wherever it comes again
        private val SOUNDS = "嗯呃额啊唔哦噢欸诶呀哈".codePoints().toArray().toSet()

        private val WIDE_MARKS = VoiceMarks.WIDE.codePoints().toArray()
        private const val ASCII_MARKS = VoiceMarks.ASCII

        // an English word's mark, a space after it before the next word (「OK. Thanks」, 「e.g. this」)
        private const val WORD_ENDS = "$ASCII_MARKS."
        private val STOPS = VoiceMarks.STOPS.codePoints().toArray()

        // marks that end a number; each of VoiceLive.ENDS among them (VoicePolishTest), so typing never cuts inside one
        internal val NUMBER_BREAKS = VoiceMarks.NUMBER_BREAKS

        /** Never deleted ([guarded]); 点 among them (三点五). */
        val NUMBER_CHARS = "一二两三四五六七八九十百千万亿零〇幺点".codePoints().toArray().toSet()

        /**
         * Idioms said with number characters that are no number (「十全十美」): here, not the pinyin dictionary,
         * which the voice path cannot reach. Four characters and more, so 「三个一心一意的人」 still has its number.
         * Each once (VoicePolishTest checks).
         */
        val IDIOMS: List<String> = """
            十全十美 一心一意 七上八下 三心二意 一五一十 四面八方 五颜六色 乱七八糟 一模一样 万无一失 一干二净
            九牛一毛 千方百计 千言万语 三言两语 一举两得 一石二鸟 独一无二 接二连三 三番五次 七嘴八舌 横七竖八
            五花八门 六神无主 百发百中 千军万马 千变万化 千家万户 万紫千红 十拿九稳 九死一生 一清二楚 不三不四
            丢三落四 颠三倒四 低三下四 说三道四 朝三暮四 四分五裂 七零八落 八九不离十 百里挑一 一日千里 一刀两断
            三长两短 一穷二白 一差二错 一来二去 两全其美 一分为二 一时半刻 三三两两 七七八八 千千万万 万万千千
            五湖四海 三头六臂 四平八稳 一言九鼎 一字千金 一诺千金 千篇一律 万众一心 一呼百应 举一反三
            一劳永逸 一本正经 一帆风顺 一路顺风 二话不说 三思而行 十字路口 九九归一 八仙过海 七十二变
            三更半夜 五光十色 十有八九 十万八千里 一千零一夜
        """.trim().split(Regex("\\s+"))

        private val IDIOM_CODES = IDIOMS.map { it.codePoints().toArray() }

        /** How far back of a stream window idioms are looked for. */
        internal val IDIOM_LONGEST = IDIOM_CODES.maxOf { it.size }

        private fun idioms(text: IntArray, idioms: List<IntArray>): List<IntRange> {
            val found = ArrayList<IntRange>()
            for (idiom in idioms) for (i in 0..text.size - idiom.size) {
                if (idiom.indices.all { text[i + it] == idiom[it] }) found += i until i + idiom.size
            }
            return found
        }

        private val PAUSE_BEFORE_MARK = Regex("[${VoiceMarks.PAUSE_BEFORE}]+(?=[。？！…，])")

        // a mark English wrote after an English letter, as English writes it: norm made it full width
        private fun kept(c: Int, run: CharSequence, out: CharSequence, english: Boolean): String {
            val afterLetter = (run.lastOrNull() ?: out.lastOrNull())?.let { it.code < ASCII && it.isLetter() } == true
            return if (english && afterLetter && c in WIDE_MARKS) ASCII_MARKS[WIDE_MARKS.indexOf(c)].toString()
            else String(Character.toChars(c))
        }

        private fun isAsciiWord(c: Int) = c < 0x80 && Character.isLetterOrDigit(c)

        private fun isDigit(c: Int) = c in '0'.code..'9'.code

        private fun isHan(c: Int) = Character.isIdeographic(c)

        // an English word, or its mark (「Yes, I」: the space after the comma kept)
        private fun endsAWord(out: StringBuilder) = out.isNotEmpty() && (isAsciiWord(out.last().code) || out.last() in WORD_ENDS)

        /**
         * For each normed character, whether the raw text had a space before it between English words or after an
         * English word's mark: the tagger reads none. [norm] keeps every letter and digit, so the k-th matches.
         */
        fun spaces(raw: String, normed: IntArray): BooleanArray {
            val wanted = ArrayList<Boolean>()
            var lastWord = false
            var gap = false
            raw.codePoints().forEach { c ->
                when {
                    isAsciiWord(c) -> {
                        wanted += lastWord && gap
                        lastWord = true
                        gap = false
                    }
                    isSpace(c) -> gap = true
                    lastWord && !gap && c < ASCII && c.toChar() in WORD_ENDS -> Unit
                    else -> {
                        lastWord = false
                        gap = false
                    }
                }
            }
            var k = 0
            return BooleanArray(normed.size) { i -> isAsciiWord(normed[i]) && wanted.getOrElse(k++) { false } }
        }

        /** For each normed character, whether it was an ASCII mark: [norm] widens both, [apply] writes this one back. */
        fun asciiMarks(raw: String, normed: IntArray): BooleanArray {
            val wasAscii = ArrayList<Boolean>()
            raw.codePoints().forEach { c ->
                if (c in WIDE_MARKS || (c < ASCII && c.toChar() in ASCII_MARKS)) wasAscii += c < ASCII
            }
            var k = 0
            return BooleanArray(normed.size) { i -> normed[i] in WIDE_MARKS && wasAscii.getOrElse(k++) { false } }
        }

        // the marks Fun-ASR writes: those the tagger writes, their ASCII forms, quotes; not ' (don't)
        // and where a block's 。 was taken out, for the labels' mark ([markAfter])
        private const val FUN_MARKS = VoiceMarks.TAGGED + ",.?!:;\"‘’" + VoiceMarks.SEAM

        // a talk's end the recognizer marked itself: its mark stays, whatever it is
        private const val RECOGNIZED_MARKS = FUN_MARKS + "…"


        // a point inside a number or a word (3.5, e.g) is part of it
        private fun isFunMark(at: Int, length: Int, code: (Int) -> Int): Boolean {
            val c = code(at)
            if (c >= Character.MIN_SUPPLEMENTARY_CODE_POINT || c.toChar() !in FUN_MARKS) return false
            if (c != '.'.code || at == 0 || at + 1 >= length) return true
            return !(isAsciiWord(code(at - 1)) && isAsciiWord(code(at + 1)))
        }

        /** [raw] without the recognizer's marks, for the tagger to put its own; a space where two English words or numbers would join. */
        fun unmarked(raw: String): String {
            val out = StringBuilder()
            for (i in raw.indices) {
                if (!isFunMark(i, raw.length) { raw[it].code }) {
                    out.append(raw[i])
                } else if (out.lastOrNull()?.let { isAsciiWord(it.code) } == true && raw.getOrNull(i + 1)?.let { isAsciiWord(it.code) } == true) {
                    out.append(' ')
                }
            }
            return out.toString()
        }

        /** [norm]ed [raw] and, per character, its space before ([spaces]), ASCII mark ([asciiMarks]) and, [unmarked], the marks after it. */
        internal class Read(val text: IntArray, val spaced: BooleanArray, val ascii: BooleanArray, val marks: Array<String>?)

        internal fun read(raw: String, unmarked: Boolean): Read {
            val all = norm(raw)
            val spaced = spaces(raw, all)
            val ascii = asciiMarks(raw, all)
            if (!unmarked) return Read(all, spaced, ascii, null)
            // norm drops the spaces that tell 「OK. Thanks」's mark from 「e.g」's point, so points are judged in raw
            val inWord = pointsInWords(raw)
            var point = 0
            val keep = all.indices.filter { i -> if (all[i] == '.'.code) inWord.getOrElse(point++) { false } else !isFunMark(i, all.size) { all[it] } }
            val marks = Array(keep.size) { "" }
            var k = -1
            for (i in all.indices) {
                if (k + 1 < keep.size && keep[k + 1] == i) {
                    k++
                } else if (k >= 0) {
                    // English reads ASCII marks after its words, Chinese wide ones
                    val wide = WIDE_MARKS.indexOf(all[i])
                    val asIs = ascii[i] && wide >= 0 && isAsciiWord(all[keep[k]])
                    marks[k] += if (asIs) ASCII_MARKS[wide].toString() else String(Character.toChars(all[i]))
                }
            }
            return Read(IntArray(keep.size) { all[keep[it]] }, BooleanArray(keep.size) { spaced[keep[it]] }, BooleanArray(keep.size), marks)
        }

        // each point [norm] keeps, in order: its ... are counted with the spaces gone, as norm counts them
        private fun pointsInWords(raw: String): List<Boolean> {
            val at = raw.indices.filter { !raw[it].isWhitespace() && raw[it] !in DROPPED }
            val out = ArrayList<Boolean>()
            var j = 0
            fun point(k: Int) = k < at.size && raw[at[k]] == '.'
            while (j < at.size) {
                if (point(j) && point(j + 1) && point(j + 2)) {
                    j += 3
                    continue
                }
                if (point(j)) out += !isFunMark(at[j], raw.length) { raw[it].code }
                j++
            }
            return out
        }

        private fun isSpace(c: Int) = c == 0x85 || (Character.isBmpCodePoint(c) && c.toChar().isWhitespace())

        /** As the tagger reads it: no spaces, title marks or ·, 「……」 and ... as one 「…」, ASCII marks full width. */
        fun norm(text: String): IntArray {
            val s = StringBuilder()
            for (c in text) if (!c.isWhitespace() && c !in DROPPED) s.append(c)
            val t = s.toString().replace("……", "…").replace("...", "…")
                .replace(',', '，').replace('?', '？').replace('!', '！').replace(':', '：').replace(';', '；')
            return t.codePoints().toArray()
        }
    }
}

/** The model's I/O (voice-eval's `export_onnx.py`): ids `[CLS] text [SEP]`, logits a label each. */
class VoicePolishVocab(vocab: List<String>, private val cls: Long, private val sep: Long, private val unk: Long) {

    private val ids = HashMap<Int, Long>(vocab.size * 2).apply {
        vocab.forEachIndexed { i, ch -> if (ch.codePointCount(0, ch.length) == 1) putIfAbsent(ch.codePointAt(0), i.toLong()) }
    }

    fun encode(text: IntArray): LongArray =
        LongArray(text.size + 2) { i ->
            when (i) {
                0 -> cls
                text.size + 1 -> sep
                else -> ids[text[i - 1]] ?: unk
            }
        }

    companion object {
        /** Each of [n] rows' best label of [logits]. */
        fun best(logits: FloatArray, n: Int, width: Int): IntArray {
            require(logits.size == n * width) { "${logits.size} logits, not $n rows of $width" }
            return IntArray(n) { row ->
                var best = 0
                for (k in 1 until width) if (logits[row * width + k] > logits[row * width + best]) best = k
                best
            }
        }
    }
}

/**
 * The tagger over streaming text: tagged on the last [window] characters, a character's labels frozen once
 * [freezeAfter] follow it or it leaves the window. Where the recogniser rewrites text, labels from the first
 * difference on are dropped, frozen ones too.
 */
class VoicePolishStream(
    private val tags: VoicePolishTags,
    private val tagger: Tagger,
    private val freezeAfter: Int = FREEZE_AFTER,
    private val window: Int = WINDOW,
    /** False only for voice-eval's goldens and `ime-eval voice-post --guard off`. */
    private val guard: Boolean = true,
    /** The user's words voice put in so far, kept as they are: before the polish now, no number rule may write 十一郎 11郎. */
    private val words: Collection<String> = emptyList(),
    /**
     * False: the recognizer wrote marks (Fun-ASR); the tagger reads the text without them, and they are written back
     * instead of its, but for the talk's end left unmarked, which takes the tagger's stop at [finish] (a block's end inside
     * the talk does not).
     */
    private val addMarks: Boolean = true,
) {
    fun interface Tagger {
        fun labels(text: IntArray): Labels
    }

    class Labels(val op: IntArray, val after: IntArray, val num: IntArray = IntArray(op.size))

    /** The frozen part polished, then the rest as recognised (a pause's mark before a mark in the rest goes only at [finish]). */
    data class Shown(val polished: String, val rest: String)

    init {
        require(freezeAfter in 0 until window) { "freezeAfter $freezeAfter, window $window" }
    }

    private var text = IntArray(0)
    private var spaced = BooleanArray(0)
    private var ascii = BooleanArray(0)
    private var marks: Array<String>? = null

    private var done = 0
    private var seenOp = IntArray(0)
    private var seenAfter = IntArray(0)
    private var seenNum = IntArray(0)

    private var frozen = 0

    // where the recognizer's segments (Fun's blocks) ended, in the tagger's characters: sentence ends where no marks
    // are, and ends that stay where they are
    private var closedEnds = emptySet<Int>()

    /** [ends]: where segments ended in [raw], by its indices, for a whole sentence said again ([VoicePolishTags.guarded]). */
    fun update(raw: String, ends: List<Int> = emptyList()): Shown {
        take(raw)
        segmentsEnded(raw, ends)
        while (done < text.size) step(nextEnd(), last = false)
        // a copy's end come with no new text (its segment closed, Fun's stop alone): judged now, not at the next words
        if (done == text.size && done > 0 && endsMoved()) step(done, last = false)
        return shown()
    }

    fun finish(raw: String, ends: List<Int> = emptyList()): String {
        take(raw)
        segmentsEnded(raw, ends)
        if (text.isEmpty()) return ""
        while (nextEnd() < text.size) step(nextEnd(), last = false)
        step(text.size, last = true)
        return tags.apply(text, seenOp.copyOf(text.size), seenAfter.copyOf(text.size), spaced, seenNum.copyOf(text.size), ascii, marks, end = true)
    }

    /** No more than are frozen; a pause's mark at its very end may still go ([VoicePolishTags.apply]). */
    fun frozenPrefix(count: Int): String {
        val n = minOf(count, frozen)
        return tags.apply(text.copyOf(n), seenOp.copyOf(n), seenAfter.copyOf(n), spaced.copyOf(n), seenNum.copyOf(n), ascii.copyOf(n), marks)
    }

    /** [frozenPrefix] of as many characters as the tagger reads of [raw]. */
    fun frozenPrefix(raw: String): String = frozenPrefix(VoicePolishTags.read(raw, !addMarks).text.size)

    // a step at most window - freezeAfter long, what it pushes out tagged with freezeAfter after it, and none past
    // what is held unfrozen ([copyStart])
    private fun nextEnd(): Int = minOf(text.size, done + window - freezeAfter, frozen + window)

    private var endsRead = emptyList<Int>()
    private var endsRaw = ""

    private fun segmentsEnded(raw: String, ends: List<Int>) {
        if (ends == endsRead && raw.startsWith(endsRaw)) return
        // labels not frozen yet are judged again with them at the next step, the last at finish
        closedEnds = ends.mapTo(HashSet()) { VoicePolishTags.read(raw.substring(0, minOf(it, raw.length)), !addMarks).text.size }
        endsRead = ends.toList()
        endsRaw = raw.substring(0, minOf(ends.maxOrNull() ?: 0, raw.length))
    }

    private fun take(raw: String) {
        val read = VoicePolishTags.read(raw, !addMarks)
        val next = read.text
        var same = 0
        val most = minOf(text.size, next.size)
        while (same < most && text[same] == next[same]) same++
        done = minOf(done, same)
        frozen = minOf(frozen, same)
        text = next
        val wasSpaced = spaced
        val wasAscii = ascii
        val wasMarks = marks
        spaced = read.spaced
        ascii = read.ascii
        marks = read.marks
        // a mark inside the frozen part may still change (Fun rewrites 「好，」 as 「好。」); only settled text is committed
        val changed = { i: Int -> spaced[i] != wasSpaced[i] || ascii[i] != wasAscii[i] || marks?.get(i) != wasMarks?.get(i) }
        if (shownCut > frozen || (0 until shownCut).any(changed)) shownCut = -1
        if (seenOp.size < text.size) {
            seenOp = seenOp.copyOf(text.size)
            seenAfter = seenAfter.copyOf(text.size)
            seenNum = seenNum.copyOf(text.size)
        }
    }

    private fun step(end: Int, last: Boolean) {
        val start = maxOf(0, end - window)
        frozen = maxOf(frozen, start)
        val part = text.copyOfRange(start, end)
        val labels = tagger.labels(part)
        val op = labels.op
        val after = labels.after
        val num = labels.num
        var hold = end
        check(op.size == end - start && after.size == end - start && num.size == end - start) { "a label each of ${end - start} characters" }
        if (guard) {
            val numbered = words.filter { w -> w.any { it.code in VoicePolishTags.NUMBER_CHARS } }.map { it.codePoints().toArray() }
            val longest = maxOf(VoicePolishTags.IDIOM_LONGEST, numbered.maxOfOrNull { it.size } ?: 0)
            val back = maxOf(longest - 1, REPEAT_LEAD)
            val leadFrom = maxOf(0, start - back)
            // the recognizer's stops and a block's pause, and its segments' ends: Fun writes no stop after a block it
            // takes as going on (「发微信给我」 again after 2.5 s); the talk's start, and its end at the last step
            val m = marks
            val ends = if (m == null && closedEnds.isEmpty()) null else BooleanArray(end - leadFrom + 1) { i ->
                val at = leadFrom + i
                at == 0 || (last && at == end) || at in closedEnds || m != null && m[at - 1].any { it in SENTENCE_ENDS }
            }
            tags.guarded(part, op, after, num, text.copyOfRange(leadFrom, start), numbered, ends)
            if (ends != null && !last) hold = copyStart(ends, leadFrom, end)
        }
        op.copyInto(seenOp, frozen, frozen - start, op.size)
        after.copyInto(seenAfter, frozen, frozen - start, after.size)
        num.copyInto(seenNum, frozen, frozen - start, num.size)
        frozen = maxOf(frozen, if (last) end else minOf(end - freezeAfter, hold))
        done = end
        steppedEnds = closedEnds
        steppedMarks = marks
    }

    private var steppedEnds = emptySet<Int>()
    private var steppedMarks: Array<String>? = null

    private fun endsMoved() = closedEnds != steppedEnds || !marks.contentEquals(steppedMarks)

    // what follows the last known end begins the sentence before it again: a copy on its way, both kept by the guard
    // only once its end is known, so neither is frozen (nor typed) before then. A stop on the text's last character
    // is not known to stay unless its block closed there (Fun writes one on every tick); a longer sentence that starts
    // alike is held too, till its first character that differs
    private fun copyStart(ends: BooleanArray, from: Int, end: Int): Int {
        val e = ((if (end in closedEnds) end else end - 1) downTo from).firstOrNull { ends[it - from] } ?: return end
        val p = (e - 1 downTo from).firstOrNull { ends[it - from] } ?: return end
        val n = e - p
        val tail = end - e
        val held = n <= VoicePolishTags.SENTENCE_LONGEST && 2 * n < window
        return if (held && tail in 1..n && (0 until tail).all { text[p + it] == text[e + it] }) p else end
    }

    // polished again only when the frozen prefix changed
    private var shownCut = -1
    private var shownPolished = ""

    private fun shown(): Shown {
        // a number going on past the frozen end shows whole in the rest, not half written (二零二 202 then 六)
        var cut = frozen
        if (cut < done && seenNum[cut] != 0) while (cut > 0 && seenNum[cut - 1] != 0) cut--
        if (cut != shownCut) {
            shownPolished = tags.apply(text.copyOf(cut), seenOp.copyOf(cut), seenAfter.copyOf(cut), spaced, seenNum.copyOf(cut), ascii, marks)
            shownCut = cut
        }
        val polished = shownPolished
        val rest = StringBuilder()
        for (i in cut until text.size) {
            if (spaced[i]) rest.append(' ')
            rest.appendCodePoint(text[i])
            marks?.let { rest.append(it[i].unseamed()) }
        }
        return Shown(polished, rest.toString())
    }

    companion object {
        const val FREEZE_AFTER = 16

        const val WINDOW = 64

        // a repeat's first copy before the window's start: REPEAT_BACK and a run's few characters
        private const val REPEAT_LEAD = VoicePolishTags.REPEAT_BACK + 12

        private const val SENTENCE_ENDS = VoiceMarks.STOPS + "?!" + VoiceMarks.SEAM
    }
}
