/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.learn.backup.AddressData as BackupAddresses
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmClock
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CardReading
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.ImportLayer
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.store.RecordStore
import org.fcitx.fcitx5.android.engine.store.Unsaved
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.util.concurrent.Executor
import java.util.concurrent.RejectedExecutionException

/**
 * [EngineDoors] over the Rust engine's binding ([RustEngine]), answering as [Engines] does. Every door on the thread
 * that made it, as [Engines]; what the binding throws comes out as Kotlin's engine throws it (a data file's fault as
 * [DataFormatException], a missing one as [IOException]), so the app's latches work alike.
 */
class RustEngines internal constructor(private val parts: Parts, open: (EngineListener, RsStart) -> RustEngineInterface) : EngineDoors {

    constructor(parts: Parts) : this(parts, { listener, start -> RustEngine.open(listener, start) })

    /**
     * What the engine is made of, as [Engines]' arguments: the platform's calls, and where the user's files are.
     * [open]: a data file by its pack path, an APK asset's path or an absolute path, as a descriptor the engine then
     * owns. [between]: runs a task on the engine's thread after the queued keys, where a commit's context is read.
     */
    class Parts(
        val open: (String) -> Opened,
        val userDir: File? = null,
        val onError: (IOException) -> Unit = {},
        val additions: () -> Added? = { null },
        val emojiShows: (String) -> Boolean = { true },
        val textShows: (String) -> Boolean = { true },
        val simplifier: Boolean = false,
        val installFile: File? = null,
        val appVersion: String = "",
        val legacyFiles: List<File> = emptyList(),
        val clock: Clock = JvmClock,
        val background: Boolean = true,
        val addresses: () -> BackupAddresses? = { null },
        val putAddresses: (BackupAddresses, Boolean) -> Unit = { _, _ -> },
        val unkept: () -> Unit = {},
        /** NativeMatrixKernel's name (PORTABLE, MLAL, SDOT); null: the best this CPU runs. */
        val kernel: String? = null,
        val between: Executor? = null,
        /** 0 debug to 3 error. */
        val log: (Int, String) -> Unit = { _, _ -> },
        /** A pack [open] said is unusable, as the app tells it (its PackUnavailableException among the causes). */
        val packUnavailable: (kind: String, status: String) -> IOException = { kind, status -> FileNotFoundException("the $kind pack is $status") },
        /** A door panicked: the panics of this engine so far. */
        val panicked: (Int) -> Unit = {},
    )

    /** [Engines.Additions] with where its files lie, which the Rust engine opens itself: the merged dictionaries' and the tables' indexes. */
    class Added(val additions: Engines.Additions, val merged: File?, val indexes: File?)

    // the additions the listener saves through: the last read, as Engines saves through the ones it read last
    private var added: Engines.Additions? = null

    private val listener = Listener()

    private val rust: RustEngineInterface = open(
        listener,
        RsStart(
            userDir = parts.userDir?.path, installFile = parts.installFile?.path, appVersion = parts.appVersion,
            legacyFiles = parts.legacyFiles.map { it.path }, additions = rsAdditions(), background = parts.background,
            readsAhead = parts.between != null, simplifier = parts.simplifier, kernel = parts.kernel, time = time(),
        ),
    )

    private fun time(): Time {
        val now = parts.clock.now()
        return Time(now, parts.clock.uptimeMillis(), parts.clock.offset(now))
    }

    // read as Kotlin's UserAdditions reads them: one that throws is unread, told, and none
    private fun rsAdditions(): RsAdditions? {
        val read = try {
            parts.additions()
        } catch (e: IOException) {
            parts.onError(e)
            added = null
            return RsAdditions("", "", "", "", null, null, false, true)
        }
        added = read?.additions
        val a = read?.additions ?: return null
        val merged = try {
            a.dictionary()?.let { file -> read.merged?.let { RsMergedRef(it.path, file.stamp) } }
        } catch (e: IOException) {
            parts.onError(e)
            null
        }
        return RsAdditions(a.phrases, a.dictionaries, a.commonWords, a.rareChars, merged, read.indexes?.path, a.dictionaryStale, false)
    }

    private inline fun <T> door(call: () -> T): T = try {
        call()
    } catch (e: EngineException) {
        throw thrown(e, parts) { panics }
    }

    // an engine whose data did not open answers every door so; Kotlin's takes its settings all the same
    private inline fun configure(call: () -> Unit) = unopened({ parts.log(LOG_WARNING, "the engine's data did not open: ${it.message}") }, call)

    // [otherwise] where the data did not open: a door Kotlin's engine answers without its data
    private inline fun <T> unopened(otherwise: (EngineException) -> T, call: () -> T): T = try {
        call()
    } catch (e: EngineException) {
        if (!e.unopened) throw thrown(e, parts) { panics }
        otherwise(e)
    }

    // the handle let go ([awaitWrites]): what is read on other threads after it is what was read last
    @Volatile
    private var freed = false

    @Volatile
    private var panicsRead = 0

    /** Panics caught at the doors and on the engine's own threads; read on any thread, after the close too. */
    val panics: Int get() = handle(panicsRead) { rust.panics().toInt().also { panicsRead = it } }

    /** The sentence model's kernel the engine runs (PORTABLE, MLAL, SDOT). */
    val kernel: String = rust.kernel()

    /** Its background work queued or running; read on any thread, after the close too. */
    val busy: Long get() = handle(0L) { rust.busy().toLong() }

    private inline fun <T> handle(freedValue: T, call: () -> T): T = if (freed) {
        freedValue
    } else {
        try {
            call()
        } catch (_: IllegalStateException) {
            // let go meanwhile on the engine's thread
            freedValue
        }
    }

    // a commit's context read between keys, a slice a time ([between]); one queued at a time
    private var reading = false

    private fun readAhead() {
        val between = parts.between ?: return
        if (reading) return
        reading = true
        try {
            between.execute(::readSlice)
        } catch (e: RejectedExecutionException) {
            // the host stopping: nothing left to read for
            reading = false
            parts.log(1, "no read ahead: ${e.message}")
        } catch (e: IllegalStateException) {
            reading = false
            parts.log(1, "no read ahead: ${e.message}")
        }
    }

    private fun readSlice() {
        reading = false
        val more = try {
            door { rust.readAhead(READ_SLICE_MICROS) }
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            // closed meanwhile, or a panic already counted: the context is read at the next commit
            parts.log(1, "read ahead: ${e.message}")
            false
        }
        if (more) readAhead()
    }

    override fun onEvent(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?): Snapshot {
        val s = door { rust.onEvent(time(), im, event, arg, learning, payload?.let(::rsAction)) }
        if (s.commit.isNotEmpty()) readAhead()
        return snapshotOf(s)
    }

    override fun candidates(im: String, from: Int, count: Int): List<Choice> = door { rust.candidates(im, from, count) }.map(::choiceOf)

    override fun offers(im: String, index: Int): Set<Offer> = offersOf(door { rust.offers(im, index) })

    // the caller's own object, kept as Engines keeps it: equal settings leave the one held (LastTableKeyboard's ===)
    override var settings: EngineSettings = EngineSettings()
        set(value) {
            if (value == field) return
            configure { rust.setSettings(rsSettings(value)) }
            val hadOwnKeys = field.ownKeyboard != null
            field = value
            // the app reads a layout's own codes through these, as Engines' settings tell them
            if (value.ownKeyboard?.also(NineKeyLetters::inUse) == null && hadOwnKeys) NineKeyLetters.clearInUse()
            heldOf = null
        }

    init {
        try {
            // the getter's default is what the engine types with till the host's settings come
            configure { rust.setSettings(rsSettings(settings)) }
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            // no one holds a half-made engine: closed here, else its writes would go on beside the next one's
            closeUnmade()
            throw e
        }
    }

    private fun closeUnmade() {
        try {
            rust.closeEngine()
        } catch (e: EngineException) {
            parts.log(LOG_ERROR, "an engine not made closed: $e")
        }
        if (!awaitWrites(UNMADE_WAIT_MILLIS)) parts.log(LOG_ERROR, "an engine not made still writes")
    }

    // what the host set: Kotlin's engine answers it with no data, so this one does where its data did not open
    private var habits = true

    override var useHabits: Boolean
        get() = unopened({ habits }) { rust.useHabits() }
        set(value) {
            habits = value
            configure { rust.setUseHabits(time(), value) }
        }

    override fun learning(
        im: String?,
        op: LearningOp,
        shown: (String) -> String,
        act: ((event: Int, index: Int, text: String) -> Boolean)?,
    ): LearningResult {
        // a setting, which Kotlin's engine takes with no data
        if (op is BackupOp.SetAuto) return unopened({ BackupResult() }) { learningResultOf(rust.learning(time(), im, rsLearningOp(op), null, null)) }
        // a callback that throws into the binding would panic it: kept, and thrown here as Engines would
        var thrown: Exception? = null
        val shownBy = object : TextShown {
            override fun shown(text: Utf16): Utf16 = try {
                shown(text)
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                thrown = thrown ?: e
                text
            }
        }
        val actBy = act?.let { a ->
            object : CandidateAct {
                override fun act(event: Int, index: Int, text: Utf16): Boolean = try {
                    a(event, index, text)
                } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                    thrown = thrown ?: e
                    false
                }
            }
        }
        val result = try {
            door { rust.learning(time(), im, rsLearningOp(op), shownBy, actBy) }
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            throw thrown ?: e
        }
        thrown?.let { throw it }
        return learningResultOf(result)
    }

    override fun context(
        im: String,
        before: String,
        learning: Boolean,
        cleared: Boolean,
        started: Boolean,
        after: String?,
        selected: Boolean,
        said: Boolean,
    ): Boolean = door { rust.context(time(), im, before, learning, cleared, started, after, selected, said) }.also { readAhead() }

    override fun make(im: String) = door { rust.make(time(), im) }

    override fun ink(ink: Action.Ink, shown: Boolean, im: String) = door { rust.ink(time(), rsAction(ink), shown, im) }

    override fun inkSent(ink: Action.Ink, im: String) = door { rust.inkSent(time(), rsAction(ink), im) }

    override fun glide(im: String, glide: Glide): Action.Glide? = glideOf(door { rust.glide(time(), im, rsGlide(glide)) }, glide)

    override val inkEnded: Int get() = door { rust.inkEnded() }

    // asked at every key of a table: the one made last while it is the same
    private var lastKeyboard: TableKeyboard? = null

    override fun tableKeyboard(im: String): TableKeyboard? {
        val k = door { rust.tableKeyboard(im) } ?: return null
        val roots = settings.tableMethodOf(im)?.second?.options?.roots
        return tableKeyboardOf(k, roots).let { made -> lastKeyboard?.takeIf { it == made } ?: made.also { lastKeyboard = it } }
    }

    override fun tableKeys(im: String): Set<Char> = tableKeysOf(door { rust.tableKeys(im) })

    override fun withheld(text: String): Boolean = door { rust.withheld(text) }

    override fun userWords(): List<UserWord> = door { rust.userWords(null) }.map(::userWordOf)

    override fun userWords(kind: UserWord.Kind): List<UserWord> = door { rust.userWords(rsKindOf(kind)) }.map(::userWordOf)

    override fun userWordCounts(): Map<UserWord.Kind, Int> = door { rust.userWordCounts() }.associate { kindOf(it.kind) to it.count.toInt() }

    override fun sameCodes(texts: Collection<String>, ims: Collection<String>): Map<String, List<Pair<String, String>>> =
        door { rust.sameCodes(texts.toList(), ims.toList()) }.associate { s -> s.text to s.codes.map { it.im to it.code } }

    override fun addWord(text: String, pinyin: String): Boolean = door { rust.addWord(time(), text, pinyin) }

    override fun blockWord(text: String, pinyin: String): Boolean = door { rust.blockWord(time(), text, pinyin) }

    override fun removeWords(words: Collection<UserWord>) = door { rust.removeWords(time(), words.map(::rsUserWord)) }

    override fun pinyinOf(text: String): String? = door { rust.pinyinOf(text) }

    override fun pinyinsOf(texts: Collection<String>): Map<String, String?> = door { rust.pinyinsOf(texts.toList()) }.associate { it.text to it.value }

    override fun charSyllables(): Map<Int, IntArray> = charSyllablesOf(door { rust.charSyllables() })

    override fun card(im: String, index: Int, text: String, paged: Boolean, shown: (String) -> String): CandidateCard? {
        var thrown: Exception? = null
        val shownBy = object : TextShown {
            override fun shown(text: Utf16): Utf16 = try {
                shown(text)
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                thrown = thrown ?: e
                text
            }
        }
        val card = door { rust.card(im, index, text, paged, shownBy) }
        thrown?.let { throw it }
        return card?.let(::candidateCardOf)
    }

    override fun charCardOf(char: String, reading: CardReading?): CharCard? =
        door { rust.charCardOf(char, reading?.let(::rsCardReading)) }?.let(::charCardOf)

    override fun wordBoundaries(texts: Collection<String>): Map<String, IntArray> =
        door { rust.wordBoundaries(texts.toList()) }.associate { b -> b.text to IntArray(b.ends.size) { b.ends[it].toInt() } }

    override fun logProbs(texts: List<String>): FloatArray = door { rust.logProbs(texts) }.toFloatArray()

    // the voice's characters' readings, copied across once an engine: the homophones read them on the decoder's thread
    private val voiceChars: Map<Char, IntArray> by lazy(LazyThreadSafetyMode.NONE) { voiceCharsOf(door { rust.voiceChars() }) }

    override fun voiceHomophones(words: List<UserWord>): VoiceHomophones =
        homophonesOf(door { rust.voiceHomophones(words.map(::rsUserWord)) }, voiceChars)

    override fun voicePick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String =
        door { rust.voicePick(rsHomophones(homophones), text, before, blocked) }

    override fun voiceStretches(texts: List<String>) = door { rust.voiceStretches(texts) }

    override fun voiceAlike(text: String): List<String> = door { rust.voiceAlike(text) }

    override fun voiceSaid(text: String, before: String?, hinted: Boolean) = door { rust.voiceSaid(time(), text, before, hinted) }

    override fun voicePutIn(text: String): VoiceEdits.Reply = replyOf(door { rust.voicePutIn(time(), text) })

    override fun voiceConfirm(before: String?, after: String?): VoiceEdits.Ask? = door { rust.voiceConfirm(time(), before, after) }?.let(::askOf)

    override fun voiceEditsEnd() = door { rust.voiceEditsEnd() }

    override fun voiceRemember(ask: VoiceEdits.Ask): Boolean = door { rust.voiceRemember(time(), rsAsk(ask)) }

    override fun voiceForget(ask: VoiceEdits.Ask) = door { rust.voiceForget(time(), rsAsk(ask)) }

    // what keep held last, by the texts' identity (voice's same 27 thousand characters at every talk), as LexiconFacade keeps it
    private var heldOf: Pair<Collection<String>, Set<String>>? = null

    override fun rareHeld(texts: Collection<String>, keep: Boolean): Set<String> {
        if (keep) heldOf?.let { (t, held) -> if (t === texts) return held }
        return door { rust.rareHeld(texts.toList()) }.toHashSet().also { if (keep) heldOf = texts to it }
    }

    override fun rareGrid(): RareGrid? = door { rust.rareGrid() }?.let(::rareGridOf)

    override fun englishWords(): List<UserWord> = door { rust.englishWords() }.map(::userWordOf)

    override fun addEnglishWord(text: String): Boolean = door { rust.addEnglishWord(time(), text) }

    override fun forgetEnglishWords(texts: Collection<String>) = door { rust.forgetEnglishWords(time(), texts.toList()) }

    // read whole, as WordImport reads them: in several calls each would be a batch of its own
    override fun importWords(lines: Sequence<String>, file: String): Engines.Imported =
        importedOf(door { rust.importWords(time(), lines.toList(), file) })

    override fun importBatches(): List<ImportLayer.Batch> = door { rust.importBatches() }.map(::batchOf)

    override fun dropImport(batch: Int): Int? = door { rust.dropImport(time(), batch) }?.toInt()

    override fun restoreImport(batch: Int): Boolean = door { rust.restoreImport(time(), batch) }

    override fun reload() {
        heldOf = null
        val a = rsAdditions()
        door { rust.reload(time(), a) }
    }

    override fun close() = configure { rust.closeEngine() }

    // the handle goes once its writes have, on the caller's thread: the binding frees all of the engine only on the
    // thread that made it, which a host restarted has ended (the rest, its core taken at the close, is little)
    @Synchronized
    override fun awaitWrites(timeoutMillis: Long): Boolean {
        if (freed) return true
        val done = rust.awaitWrites(timeoutMillis.coerceAtLeast(0).toULong())
        if (done) {
            panicsRead = rust.panics().toInt()
            freed = true
            (rust as? AutoCloseable)?.close()
        }
        return done
    }

    private inner class Listener : EngineListener {
        // what the platform throws stays here: thrown into the binding it would be a panic there
        private inline fun <T> caught(what: String, otherwise: T, call: () -> T): T = try {
            call()
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            parts.log(LOG_ERROR, "$what: $e")
            otherwise
        }

        override fun open(path: String): Opened = try {
            parts.open(path)
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Opened.Missing("$path: $e")
        }

        override fun onError(kind: ErrorKind, message: String) = caught("onError", Unit) {
            parts.onError(
                when (kind) {
                    ErrorKind.KEPT_ASIDE -> RecordStore.KeptAside(message)
                    ErrorKind.UNSAVED -> Unsaved(message)
                    ErrorKind.DATA, ErrorKind.OTHER -> IOException(message)
                },
            )
        }

        override fun unkept() = caught("unkept", Unit) { parts.unkept() }

        override fun shows(text: String, emoji: Boolean): Boolean = caught("shows", true) {
            if (emoji) parts.emojiShows(text) else parts.textShows(text)
        }

        override fun now(): Long = caught("now", System.currentTimeMillis()) { parts.clock.now() }

        override fun offset(at: Long): Int = caught("offset", 0) { parts.clock.offset(at) }

        // refused as Engines refuses: the additions' save throws where the file was not read
        override fun savePhrases(text: String): Boolean = caught("savePhrases", false) {
            added?.savePhrases?.invoke(CustomPhrases.parse(text))
            added != null
        }

        override fun saveCommonWords(text: String): Boolean = caught("saveCommonWords", false) {
            added?.saveCommonWords?.invoke(CommonWords.parse(text).words)
            added != null
        }

        override fun dictionaryPending(): Boolean = caught("dictionaryPending", true) { added?.dictionaryPending?.invoke() == true }

        // the stamp the app named no longer opens: what it compiles next is read at the next reload
        override fun mergedUnreadable() = parts.log(LOG_WARNING, "the merged dictionaries did not open")

        override fun addresses(): AddressData? = caught("addresses", null) { parts.addresses()?.let { AddressData(it.counts, it.addresses) } }

        override fun putAddresses(data: AddressData, merge: Boolean) = caught("putAddresses", Unit) {
            parts.putAddresses(BackupAddresses(data.counts, data.addresses), merge)
        }

        override fun log(level: Int, message: String) = caught("log", Unit) { parts.log(level, message) }
    }

    internal companion object {
        /** What the binding threw, as Kotlin's engine throws it; a panic told with the engine's panics so far. */
        fun thrown(e: EngineException, parts: Parts, panics: () -> Int): Exception = when (e) {
            is EngineException.Data -> DataFormatException("${e.file}: ${e.reason}", e)
            is EngineException.Io -> IOException("${e.file}: ${e.reason}", e)
            is EngineException.PackUnavailable -> parts.packUnavailable(e.kind, e.status)
            is EngineException.Panic -> {
                parts.panicked(panics())
                IllegalStateException("the Rust engine panicked: ${e.reason}", e)
            }
            is EngineException.OffThread -> IllegalStateException("the Rust engine called off its thread", e)
            is EngineException.Reentry -> IllegalStateException("the Rust engine called back into while busy", e)
            is EngineException.Closed -> IllegalStateException("the Rust engine is closed", e)
        }

        private val EngineException.unopened: Boolean
            get() = this is EngineException.Data || this is EngineException.Io || this is EngineException.PackUnavailable

        const val READ_SLICE_MICROS = 2_000uL
        const val UNMADE_WAIT_MILLIS = 5_000L
        const val LOG_WARNING = 2
        const val LOG_ERROR = 3
    }
}
