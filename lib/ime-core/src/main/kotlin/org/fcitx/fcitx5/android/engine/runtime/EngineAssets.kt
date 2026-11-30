/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.device.CorePin
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CHAIZI_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CHAR_INFO_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CHAR_LEVELS_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.EMOJI_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.LARGE_MODEL
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SENTENCE_MODEL
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.STROKE_DATA
import org.fcitx.fcitx5.android.engine.data.CharLevels
import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.data.NgramModel
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.Vocabulary
import org.fcitx.fcitx5.android.engine.english.EnglishData
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.phrase.EmojiData
import org.fcitx.fcitx5.android.engine.phrase.KeyedParts
import org.fcitx.fcitx5.android.engine.pinyin.LatinWords
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.SettingsMemo
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.reading.ToneMark
import org.fcitx.fcitx5.android.engine.rerank.GatedPicker
import org.fcitx.fcitx5.android.engine.rerank.LargeHandle
import org.fcitx.fcitx5.android.engine.rerank.MatrixKernel
import org.fcitx.fcitx5.android.engine.rerank.PinnedPicker
import org.fcitx.fcitx5.android.engine.rerank.Reranker
import org.fcitx.fcitx5.android.engine.rerank.SentenceModel
import org.fcitx.fcitx5.android.engine.rerank.SentencePicker
import org.fcitx.fcitx5.android.engine.stroke.StrokeIndex
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.StrokeWords
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.fcitx.fcitx5.android.engine.user.imports.WordText
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import org.fcitx.fcitx5.android.input.voice.VoiceRerank
import java.io.IOException
import java.util.concurrent.Callable
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executor
import java.util.concurrent.FutureTask
import java.util.concurrent.atomic.AtomicInteger

/**
 * What [Engines] reads from the app's assets, each on first ask and kept: pinyin data and what its sessions
 * share, the sentence models, strokes, English, emoji and more. Unreadable files go to [onError]. Runs on the
 * fcitx thread, except [pinyinData], which Engines' warm-up reads ahead.
 */
internal class EngineAssets(
    private val blobs: Blobs,
    private val onError: (IOException) -> Unit,
    private val kernel: MatrixKernel?,
    private val emojiShows: (String) -> Boolean = { true },
    private val textShows: (String) -> Boolean = { true },
) {

    // signed with the app, so no checksum pass; synchronized lazy because the warm-up thread reads it too
    val pinyinData by lazy { PinyinData.load(blobs.load(PINYIN_DATA), verify = false) }

    // Latin words pinyin reads as typed in lower case (iphone for iPhone); warmed up off the fcitx thread too
    val latinWords by lazy { LatinWords.of(pinyinData.dictionary) }

    // none if missing or unreadable (a stale VERSION): English then suggests nothing and [onError] is told
    val englishData: EnglishData? by lazy(LazyThreadSafetyMode.NONE) {
        readOr(null, "cannot read $ENGLISH_DATA: $NO_ENGLISH") {
            EnglishData.load(blobs.load(ENGLISH_DATA), verify = false) { onError(IOException("$ENGLISH_DATA: $NO_ENGLISH", it)) }
        }
    }

    // shared by the pinyin sessions; 联想 reads it at a table's first commit (half a second on a phone), so
    // it is built on the warm-up thread under a lock
    val charSyllables by lazy { Predictor.charReadingsOf(pinyinData.dictionary, pinyinData.vocabulary) }

    private var extensions: Array<IntArray?>? = null

    // the user model and counts version [extensions] was made for; [extensionsMixed] once two models asked
    private var extensionsUser: UserModel? = null
    private var extensionsMixed = false
    private var extensionsCounts = 0

    /** Where the pinyin decoders over [user] keep the longer words they look ahead to: one array per user model, made at need, remade after [dropDecoderExtensions]. */
    fun decoderExtensions(user: UserModel?): Array<IntArray?> {
        extensions?.let { held ->
            if (user !== extensionsUser) extensionsMixed = true
            return held
        }
        return arrayOfNulls<IntArray>(pinyinData.dictionary.nodeCount).also {
            extensions = it
            extensionsUser = user
            extensionsMixed = false
            extensionsCounts = user?.countsVersion ?: 0
            extensionsMade++
        }
    }

    /** For the tests. */
    internal fun extensionsPicked(): List<Int> = extensions?.flatMap { it?.filter { w -> w >= 0 } ?: emptyList() } ?: emptyList()

    /** For the tests: a setting change must not make a new one. */
    internal var extensionsMade = 0
        private set

    /** For the next sessions: the user's words may since have been cleared, imported or forgotten. */
    fun dropDecoderExtensions() {
        extensions = null
        // nor keep the old model reachable till the next is made
        extensionsUser = null
        extensionsMixed = false
    }

    /** [dropDecoderExtensions] unless the same user model's counts are unchanged since the array was made, so a setting change does not redo the look-ups. */
    fun dropDecoderExtensionsIfLearned() {
        if (extensions == null) return
        if (extensionsMixed) return dropDecoderExtensions()
        val user = extensionsUser ?: return
        if (user.countsVersion != extensionsCounts) dropDecoderExtensions()
    }

    /**
     * A sentence model's [Reranker], read on first ask; dropped when turned off, read again when turned on. Its
     * task is made and dropped on the fcitx thread; the model, made whole inside it, reaches whichever thread gets it.
     */
    inner class ModelFile(private val path: String) {
        @Volatile
        private var task: FutureTask<Reranker>? = null
        private var limit = 0

        // the failed task already told, so a model that does not read is reported once
        private var told: FutureTask<Reranker>? = null

        // the task already handed to a background executor: each high-level session asks again
        private var preloaded: FutureTask<Reranker>? = null

        // [ahead] where the reranker is first made: what reads a commit's context ahead
        private fun task(limit: Int, ahead: Executor?): FutureTask<Reranker> {
            task?.let { made ->
                check(limit == this.limit) { "$path's reranker compares ${this.limit} readings, not $limit" }
                return made
            }
            val ahead = ahead?.let(::pinnedOn)
            return FutureTask(Callable { Reranker(SentenceModel.load(blobs.load(path), kernel = kernel ?: MatrixKernel.JVM), limit = limit, ahead = ahead) })
                .also {
                    task = it
                    this.limit = limit
                }
        }

        /**
         * The one reranker over the model, read on this thread unless already reading elsewhere; a model is asked with
         * one limit. [ahead]: where it reads a commit's context (`Reranker.ahead`), null on the asking thread.
         */
        fun reranker(limit: Int, ahead: Executor? = null): Reranker? = Handle(task(limit, ahead)).get()

        /** The reranker as it will be once read, without reading it yet. */
        fun handle(limit: Int, ahead: Executor? = null): LargeHandle = Handle(task(limit, ahead))

        /** Starts reading on [executor], so the first key that needs the model need not wait for all of it; [ahead] as [handle]'s. */
        fun preload(limit: Int, executor: Executor, ahead: Executor? = executor) {
            val task = task(limit, ahead)
            if (task === preloaded) return
            preloaded = task
            executor.execute(task)
        }

        fun drop() {
            task?.cancel(false)
            task = null
            // a done read ahead holds its model: kept, a lowered level would keep the memory it lowers for
            preloaded = null
        }

        /** [Reranker.stopReading] where the model was read; none is read for it. */
        fun stopReading() {
            val made = task?.takeIf { it.isDone && !it.isCancelled } ?: return
            runCatching { made.get() }.getOrNull()?.stopReading()
        }

        private inner class Handle(private val task: FutureTask<Reranker>) : LargeHandle {
            override fun loaded(): Reranker? = if (task.isDone) get() else null

            override fun get(): Reranker? {
                // run() does nothing where another thread has it or it is done: get() then waits or returns
                task.run()
                if (task.isCancelled) return null
                return try {
                    task.get()
                } catch (e: ExecutionException) {
                    // out of memory too: the picks are then the small model's or the decoder's
                    if (told !== task) {
                        told = task
                        onError(IOException("cannot read $path: pinyin reads without it", e.cause))
                    }
                    null
                }
            }
        }
    }

    val sentenceModel = ModelFile(SENTENCE_MODEL)
    val largeModel = ModelFile(LARGE_MODEL)

    /** The sentence models' reads ahead given up: the engine is closing. */
    fun stopReading() {
        sentenceModel.stopReading()
        largeModel.stopReading()
    }

    /** Where the matrix work runs: the kernel's cores, or anywhere. */
    val pin: CorePin get() = kernel?.pin ?: CorePin.NONE

    // pinned on the thread that runs it, as a thread started inside a pin would keep it
    private fun pinnedOn(executor: Executor) = Executor { work -> executor.execute { pin.run(work::run) } }

    /**
     * What picks the first sentence at [level]: none at low; the small model at medium; at high the small one, the
     * large deciding where the small is unsure (by the nine keys' gate where [nineKeys]: 九键, 14/18 键, 注音). The
     * large is read at its first such key, or ahead on [background]. None where the small cannot be read, and then
     * the large is not read either. On [reads] each model reads a commit's context, so the commit need not wait.
     */
    fun picker(level: ModelLevel, nineKeys: Boolean, background: Executor? = null, reads: Executor? = background): SentencePicker? {
        if (level < ModelLevel.MEDIUM) return null
        val small = sentenceModel.reranker(Reranker.LIMIT, reads) ?: return null
        if (level < ModelLevel.HIGH) return PinnedPicker(small, pin)
        background?.let { largeModel.preload(Reranker.LIMIT, it, reads) }
        return PinnedPicker(GatedPicker.of(small, largeModel.handle(Reranker.LIMIT, reads), nineKeys), pin)
    }

    fun pinyinOf(text: String, strayFirst: Boolean = false): String? = pinyinsOf(listOf(text), strayFirst)[text]

    /**
     * How the dictionary reads each of [texts], one walk for all. [strayFirst] walks the unread pieces again
     * from every root child, as a first character may read differently inside a word (了 liao in 了解); about
     * a hundred times the cost, so not for tables' as-typed asks.
     */
    fun pinyinsOf(texts: Collection<String>, strayFirst: Boolean = false): Map<String, String?> {
        val offsets = texts.associateWith { text ->
            val chars = text.codePointCount(0, text.length)
            if (chars == 0 || chars > MAX_WORD_CHARS) null
            else IntArray(chars + 1) { if (it == chars) text.length else text.offsetByCodePoints(0, it) }
        }
        val dictionary = pinyinData.dictionary
        val vocabulary = pinyinData.vocabulary
        val found = WordText.readings(dictionary, vocabulary, piecesOf(offsets, 1))
        val missed = if (strayFirst) strayPieces(offsets, found) else emptySet()
        val readings = if (missed.isEmpty()) found else found + WordText.readings(dictionary, vocabulary, missed, strayFirst = true)
        return offsets.mapValues { (text, at) -> at?.let { reading(text, it, readings) } }
    }

    /** The pieces of two+ characters [found] lacks from texts not read whole, for the stray-first walk; empty means no second walk. */
    internal fun strayPieces(offsets: Map<String, IntArray?>, found: Map<String, IntArray>): Set<String> =
        piecesOf(offsets.filterKeys { it !in found }, 2) - found.keys

    /**
     * Every piece of [least] to [MAX_PIECE_CHARS] characters of each text ([offsets] its characters' starts): no
     * dictionary word is longer, and a sentence's every piece would be thousands of strings a line of an import.
     */
    internal fun piecesOf(offsets: Map<String, IntArray?>, least: Int): HashSet<String> {
        val pieces = HashSet<String>()
        for ((text, at) in offsets) {
            if (at == null) continue
            for (i in 0 until at.size - least) for (j in i + least..minOf(at.size - 1, i + MAX_PIECE_CHARS)) pieces += text.substring(at[i], at[j])
        }
        return pieces
    }

    // as few dictionary words as make [text] up, split at [offsets]
    private fun reading(text: String, offsets: IntArray, readings: Map<String, IntArray>): String? {
        val chars = offsets.size - 1
        // fewest pieces to each character, and the piece that got there
        val fewest = IntArray(chars + 1) { if (it == 0) 0 else Int.MAX_VALUE }
        val from = IntArray(chars + 1)
        for (j in 1..chars) for (i in 0 until j) {
            if (fewest[i] == Int.MAX_VALUE || text.substring(offsets[i], offsets[j]) !in readings) continue
            if (fewest[i] + 1 < fewest[j]) {
                fewest[j] = fewest[i] + 1
                from[j] = i
            }
        }
        if (fewest[chars] == Int.MAX_VALUE) return null
        val syllables = ArrayList<Int>()
        var j = chars
        while (j > 0) {
            val i = from[j]
            syllables.addAll(0, readings.getValue(text.substring(offsets[i], offsets[j])).asList())
            j = i
        }
        return Syllables.spelled(syllables.size) { syllables[it] }
    }

    private val textWords by lazy(LazyThreadSafetyMode.NONE) { TextWords(pinyinData.model, pinyinData.wordIndex) }

    fun wordBoundaries(texts: Collection<String>): Map<String, IntArray> = texts.associateWith { textWords.boundaries(it, splitLong = true) }

    fun logProbs(texts: List<String>): FloatArray = FloatArray(texts.size) { textWords.logProb(texts[it]) }

    /** The user's [words] for voice homophones: each read as typed with the dictionary's tones (any tone its character has where unknown); each character's readings all heard. */
    fun voiceHomophones(words: List<UserWord>): VoiceHomophones {
        val data = pinyinData
        return VoiceHomophones.of(
            words,
            readingsOf = ::voiceWordReadings,
            // looked up in the mapped table (stateless reads, any thread), not copied to the heap
            charReadings = ::voiceReadings,
        )
    }

    /** Per character, as voice reads user words; null if its pinyin does not spell it. */
    fun voiceWordReadings(w: UserWord): List<IntArray>? {
        val data = pinyinData
        val syllables = w.pinyin.split(' ', '\'').filter { it.isNotEmpty() }.map(Syllables::id).toIntArray()
        if (syllables.size != w.text.length || syllables.any { it < 0 }) return null
        val tones = data.tones.tones(w.text, syllables, textWords.id(w.text).takeIf { it != NgramModel.NO_WORD } ?: -1)
        return syllables.indices.map { k ->
            val tone = tones?.get(k)?.toInt() ?: ToneMark.NONE
            if (tone != ToneMark.NONE) intArrayOf(VoiceHomophones.reading(syllables[k], tone))
            else data.charReadings.of(w.text[k].code).filter { it.syllable == syllables[k] }.map { VoiceHomophones.reading(it.syllable, it.tone) }.toIntArray()
        }
    }

    /** As [VoiceHomophones.reading] packs them; null for none. */
    fun voiceReadings(c: Char): IntArray? {
        val of = pinyinData.charReadings.of(c.code)
        return if (of.isEmpty()) null else IntArray(of.size) { VoiceHomophones.reading(of[it].syllable, of[it].tone) }
    }

    /** The user's words put in [text] as [VoiceHomophones.pick] judges, scored as heard: marks and spaces left out. */
    fun voicePick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String {
        val spans = homophones.candidates(text)
        if (spans.isEmpty()) return text
        val ok = voiceHomophonesAllowed(spans)
        val allowed = spans.filterIndexed { i, _ -> ok[i] }
        if (allowed.isEmpty()) return text
        val after = VoiceRerank.bare(before).takeLast(VOICE_BEFORE)
        return homophones.pick(text, allowed, blocked) { texts -> FloatArray(texts.size) { textWords.logProb(VoiceRerank.bare(texts[it]), after) } }
    }

    /**
     * Other writings voice may type for [text]: for a word, the dictionary's words read as it is, tones too, as long;
     * for one character, the common characters of any of its readings. Commonest first.
     */
    fun voiceAlike(text: String): List<String> {
        val chars = text.codePointCount(0, text.length)
        if (chars == 0 || chars > MAX_WORD_CHARS) return emptyList()
        val data = pinyinData
        val readings = if (chars == 1) {
            data.charReadings.of(text.codePointAt(0)).map { intArrayOf(it.syllable) to byteArrayOf(it.tone.toByte()) }
        } else {
            val syllables = pinyinOf(text)?.split(' ')?.map(Syllables::id)?.toIntArray()
            if (syllables == null || syllables.any { it < 0 }) return emptyList()
            listOf(syllables to data.tones.tones(text, syllables, textWords.id(text)))
        }
        val out = LinkedHashSet<String>()
        for ((syllables, tones) in readings) {
            val node = data.dictionary.find(syllables).takeIf { it >= 0 } ?: continue
            for (i in 0 until data.dictionary.wordCount(node)) {
                val id = data.dictionary.word(node, i)
                val way = data.vocabulary.word(id)
                val alike = way != text && way.codePointCount(0, way.length) == chars && (chars > 1 || commonChar(way, id)) &&
                    (tones == null || tones.contentEquals(data.tones.tones(way, syllables, id)))
                if (alike) out += way
                if (out.size == VOICE_ALIKE) return out.toList()
            }
        }
        return out.toList()
    }

    // a held character's stand-in is one 生僻字屏蔽 never holds back; without the levels, a common word by the model
    private fun commonChar(c: String, id: Int): Boolean = charLevels?.let {
        it.of(c.codePointAt(0)).let { level -> level == CharLevels.Level.L1 || level == CharLevels.Level.L2 }
    } ?: (pinyinData.model.score(id) >= COMMON_WORD)

    /** By the dictionary's words and the model's counts. */
    fun voiceHomophonesAllowed(spans: List<VoiceHomophones.Span>): BooleanArray {
        val data = pinyinData
        // readings of the words in them (VoiceHomophones.allowed reads each), one dictionary walk for all
        val wordTexts = HashSet<String>()
        for (span in spans) {
            val text = span.text
            for (from in 0 until text.length - 1) {
                for (to in from + 2..text.length) text.substring(from, to).takeIf { textWords.id(it) != NgramModel.NO_WORD }?.let(wordTexts::add)
            }
        }
        val readings by lazy(LazyThreadSafetyMode.NONE) { WordText.readings(data.dictionary, data.vocabulary, wordTexts) }
        val dictionary = object : VoiceHomophones.Dictionary {
            override fun isWord(text: String) = textWords.id(text) != NgramModel.NO_WORD

            override fun isCommon(text: String): Boolean {
                val id = textWords.id(text)
                return id != NgramModel.NO_WORD && data.model.score(id) >= COMMON_WORD
            }

            override fun wordReading(text: String): IntArray? {
                val id = textWords.id(text).takeIf { it != NgramModel.NO_WORD } ?: return null
                val syllables = readings[text] ?: return null
                val tones = data.tones.tones(text, syllables, id) ?: return null
                return IntArray(syllables.size) { VoiceHomophones.reading(syllables[it], tones[it].toInt()) }
            }
        }
        return BooleanArray(spans.size) { VoiceHomophones.allowed(spans[it], dictionary) }
    }

    // none if the app has not got them
    private val emoji: EmojiData by lazy {
        readOr(EmojiData.EMPTY, "cannot read $EMOJI_DATA: no emoji candidates") {
            EmojiData.read(Charsets.UTF_8.decode(blobs.load(EMOJI_DATA)))
        }
    }

    // per emoji, on first offer: a font lookup each
    private val shown = HashMap<String, Boolean>()

    /** Leaving out those the phone cannot draw. */
    fun emojiOf(word: String): List<String> = emoji.of(word).filter { shown.getOrPut(it) { emojiShows(it) } }

    // none if the app has not got them
    private val chaizi: Chaizi by lazy {
        readOr(Chaizi.EMPTY, "cannot read $CHAIZI_DATA: no characters by their parts") {
            Chaizi.read(Charsets.UTF_8.decode(blobs.load(CHAIZI_DATA)))
        }
    }

    /** None known if the app has not got them. */
    val charInfo: CharInfo by lazy {
        readOr(CharInfo.EMPTY, "cannot read $CHAR_INFO_DATA: no radicals or strokes on a character's card") {
            CharInfo.load(blobs.load(CHAR_INFO_DATA), verify = false)
        }
    }

    /** Characters' 生僻字屏蔽 groups; null (told once) if unreadable, turning blocking off rather than guessing by ranges, which would hold back common table characters. */
    val charLevels: CharLevels? by lazy(LazyThreadSafetyMode.NONE) {
        readOr(null, "cannot read $CHAR_LEVELS_DATA: 生僻字屏蔽 off") { CharLevels.load(blobs.load(CHAR_LEVELS_DATA), verify = false) }
    }

    // [read], or [fallback] with [onError] told [message] when the file is missing, unreadable or malformed:
    // the one rule for every optional file here
    private inline fun <T> readOr(fallback: T, message: String, read: () -> T): T = try {
        read()
    } catch (e: IOException) {
        onError(IOException(message, e))
        fallback
    } catch (e: DataFormatException) {
        onError(IOException(message, e))
        fallback
    } catch (e: IllegalArgumentException) {
        onError(IOException(message, e))
        fallback
    }

    // per character found by parts: a rare one may be past the phone's font
    private val drawn = HashMap<String, Boolean>()

    /** Leaving out those the phone cannot draw. */
    fun chaiziOf(letters: String): List<Pair<String, String>> =
        chaizi.of(letters).filter { drawn.getOrPut(it) { textShows(it) } }.map { it to charReading(it) }

    // grouped keyboards' 拆字 tables, by keys and 双拼 scheme (null: full pinyin's); a keyboard is only known by its first key.
    // Each built under its own lock: a U waits for its keyboard's table alone, not for the others the warm-up builds before it
    private val keyedParts = SettingsMemo<Pair<NineKeyLetters, ShuangpinScheme?>, PartsTable>(KEYED_PARTS) { (letters, scheme) ->
        PartsTable { weight -> KeyedParts.of(chaizi, letters, scheme, weight) }
    }

    fun keyedParts(letters: NineKeyLetters, scheme: ShuangpinScheme?): KeyedParts = keyedParts[letters to scheme].get(::charWeights)

    /** Those of [tables] not built yet, the dictionary's weights walked once for them all. */
    fun warmUpKeyedParts(tables: List<Pair<NineKeyLetters, ShuangpinScheme?>>) {
        val weight by lazy(LazyThreadSafetyMode.NONE) { charWeights() }
        for (t in tables) keyedParts[t].get { weight }
    }

    internal fun keyedPartsBuilt(letters: NineKeyLetters, scheme: ShuangpinScheme?): Boolean = keyedParts.peek(letters to scheme)?.built == true

    /** For tests: how often the dictionary was walked for 拆字's weights. */
    internal val weightWalks = AtomicInteger()

    private class PartsTable(private val make: ((String) -> Float) -> KeyedParts) {
        @Volatile
        private var made: KeyedParts? = null

        val built: Boolean get() = made != null

        @Synchronized
        fun get(weight: () -> (String) -> Float): KeyedParts = made ?: make(weight()).also { made = it }
    }

    /** [found] (KeyedParts') leaving out those the phone cannot draw, at most [KeyedParts.MAX], with their reading hints. */
    fun shownParts(found: List<String>): List<Pair<String, String>> =
        found.asSequence().filter { drawn.getOrPut(it) { textShows(it) } }.take(KeyedParts.MAX).map { it to charReading(it) }.toList()

    // orders 拆字's characters otherwise alike; walked per build, not kept (tens of thousands of entries)
    private fun charWeights(): (String) -> Float {
        weightWalks.incrementAndGet()
        return KeyedParts.weights(pinyinData)
    }

    /** Every character findable by parts, shown or not: for 生僻字屏蔽's grid. */
    fun chaiziChars(): Sequence<String> = chaizi.all()

    private var strokeTable: Strokes? = null
    private var strokesTried = false

    // synchronized with the 笔画 getters below: the warm-up thread makes them too
    @Synchronized
    fun strokes(): Strokes? {
        if (!strokesTried) {
            strokesTried = true
            strokeTable = readOr(null, "cannot read $STROKE_DATA: no lookup by strokes") {
                val words = pinyinData.wordIndex
                val model = pinyinData.model
                Strokes(CodeTable.load(blobs.load(STROKE_DATA), verify = false)) { c ->
                    val id = words.find(c)
                    if (id < 0) Float.NEGATIVE_INFINITY else model.score(id)
                }
            }
        }
        return strokeTable
    }

    private var strokeIndex: StrokeIndex? = null
    private var strokeWords: StrokeWords? = null

    /** 笔画's characters, the mainland's stroke order ahead; null without the strokes. */
    @Synchronized
    fun strokeIndex(): StrokeIndex? = strokeIndex ?: strokes()?.let { s ->
        StrokeIndex(s) { c, pattern, whole -> charInfo.orderMatches(c, pattern, StrokeKeys.WILDCARD, whole) }.also { strokeIndex = it }
    }

    /** 笔画's words, the sentence model's of 2 to 4 characters; their buckets made by the warm-up, else aside at the first 分词. */
    @Synchronized
    fun strokeWords(): StrokeWords? = strokeWords ?: strokes()?.let { s ->
        val vocabulary = pinyinData.vocabulary
        val model = pinyinData.model
        // its own: made on the warm-up thread. A word the model mostly splits (是不是) scores low whole, so it scores as split if
        // likelier; whole too, as a word past the model's (16 743 of them) scores `<unk>` whole and may split worse
        val split = TextWords(model, pinyinData.wordIndex)
        val scratch = TextWords.Scratch()
        val word = VocabularyWord(vocabulary)
        val score = StrokeWords.Score { id ->
            word.id = id
            maxOf(model.score(id), split.logProb(word, NgramModel.NO_WORD, NgramModel.NO_WORD, scratch))
        }
        StrokeWords(s, vocabulary.size, vocabulary::word, score, vocabulary::length, vocabulary::char).also { strokeWords = it }
    }

    // a warm-up queued as 笔画 came up may run after it was switched away from: it would make what was let go
    private var strokesWanted = false

    /** 笔画 is up: [warmUpStrokes] makes its ranks and word buckets till [dropStrokes]. */
    @Synchronized
    fun wantStrokes() {
        strokesWanted = true
    }

    /** 笔画's ranks and word buckets, made off the fcitx thread before its first key and first 分词. */
    fun warmUpStrokes() {
        wanted { strokeIndex() }?.warm()
        wanted { strokeWords() }?.build()
    }

    @Synchronized
    private fun <T> wanted(make: () -> T?): T? = if (strokesWanted) make() else null

    /** Lets 笔画's ranks and word buckets go (megabytes) while another input method types; the table's own order stays. */
    @Synchronized
    fun dropStrokes() {
        strokesWanted = false
        strokeIndex = null
        strokeWords = null
    }

    internal val strokesHeld: Boolean @Synchronized get() = strokeIndex != null || strokeWords != null

    // a character's readings, likeliest first, for the stroke lookup and part hints: a polyphone drawn as one
    // (CandidateReadings.ofHint), and a part blocked by them
    private val charReadings: Map<String, String> by lazy {
        val dictionary = pinyinData.dictionary
        val vocabulary = pinyinData.vocabulary
        val readings = HashMap<String, MutableList<Pair<Float, String>>>()
        val first = dictionary.firstChild(dictionary.root)
        for (node in first until first + dictionary.childCount(dictionary.root)) {
            for (i in 0 until dictionary.wordCount(node)) {
                val word = dictionary.word(node, i)
                if (vocabulary.length(word) != 1) continue
                readings.getOrPut(vocabulary.word(word)) { ArrayList() } +=
                    dictionary.weight(node, i) to Syllables.spelling(dictionary.syllable(node))
            }
        }
        readings.mapValues { (_, r) ->
            r.sortedByDescending { it.first }.map { it.second }.distinct().take(MAX_READINGS).joinToString("/")
        }
    }

    fun charReading(c: String): String = charReadings[c].orEmpty()

    /** Reads the aside sources (emoji, parts, readings) on the warm-up thread rather than at the first key; only those in use. Their lazies are synchronized for it. */
    fun warmUpAside(emoji: Boolean, chaizi: Boolean, charReadings: Boolean) {
        if (emoji) this.emoji
        if (chaizi) this.chaizi
        if (charReadings) this.charReadings
    }

    private companion object {
        // log10 unigram at or above which a dictionary word is too common to cut: a stretch across its edge is not replaced
        const val COMMON_WORD = -5.5f

        // a few to score: the dictionary has them commonest first
        const val VOICE_ALIKE = 8

        // the model reads two words back: a few characters are enough
        const val VOICE_BEFORE = 8

        // a sentence added by hand is read too (长句联想 offers it); its pieces are walked as deep
        const val MAX_WORD_CHARS = 32

        // the longest piece looked up: texts up to 8 characters read as before, a longer one from pieces of them
        const val MAX_PIECE_CHARS = 8

        const val MAX_READINGS = 3

        // full pinyin's four keyboards and 双拼's three
        const val KEYED_PARTS = 8

        const val NO_ENGLISH = "English suggests nothing"
    }
}

// a vocabulary word read in place: 笔画's scores read each of 390 000 once, no string made for one
private class VocabularyWord(private val vocabulary: Vocabulary) : CharSequence {
    var id = 0
    override val length: Int get() = vocabulary.length(id)

    override fun get(index: Int): Char = vocabulary.char(id, index)

    override fun subSequence(startIndex: Int, endIndex: Int): CharSequence = vocabulary.word(id).subSequence(startIndex, endIndex)
}
