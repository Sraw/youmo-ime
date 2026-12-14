/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.device.CorePin
import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession
import org.fcitx.fcitx5.android.engine.learn.backup.AddressData as BackupAddresses
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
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
import org.fcitx.fcitx5.android.engine.rs.ffi.AddressData
import org.fcitx.fcitx5.android.engine.rs.ffi.CandidateAct
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineListener
import org.fcitx.fcitx5.android.engine.rs.ffi.ErrorKind
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAdditions
import org.fcitx.fcitx5.android.engine.rs.ffi.RsDoorStats
import org.fcitx.fcitx5.android.engine.rs.ffi.RsMergedRef
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSettings
import org.fcitx.fcitx5.android.engine.rs.ffi.RsStart
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTableKeyboard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceSet
import org.fcitx.fcitx5.android.engine.rs.ffi.RustEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RustEngineInterface
import org.fcitx.fcitx5.android.engine.rs.ffi.TextShown
import org.fcitx.fcitx5.android.engine.rs.ffi.Time
import org.fcitx.fcitx5.android.engine.rs.ffi.Utf16
import org.fcitx.fcitx5.android.engine.rs.ffi.libraryReady
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineRemaking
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
import org.fcitx.fcitx5.android.engine.table.TableRoots
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.util.concurrent.Executor
import java.util.concurrent.FutureTask
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.TimeUnit

/**
 * [EngineDoors] over the Rust engine's binding ([RustEngine]), answering as [Engines] does. Every door on the thread
 * that made it, as [Engines]; what the binding throws comes out as Kotlin's engine throws it (a data file's fault as
 * [DataFormatException], a missing one as [IOException]), so the app's latches work alike.
 */
/**
 * Loads the library and checks the binding's checksums (some 40 ms on a phone), and binds [JniDoor]'s natives: on a
 * thread of the caller's ahead of the first engine, which then starts without them.
 */
fun preloadRustEngine() {
    libraryReady()
    JniDoor.load()
}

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
        /** The profile's SDOT trial passed: SDOT even where the CPU does not report it. */
        val kernelTested: Boolean = false,
        val between: Executor? = null,
        /** 0 debug to 3 error. */
        val log: (Int, String) -> Unit = { _, _ -> },
        /** A pack [open] said is unusable, as the app tells it (its PackUnavailableException among the causes). */
        val packUnavailable: (kind: String, status: String) -> IOException = { kind, status -> FileNotFoundException("the $kind pack is $status") },
        /** A door panicked: the panics of this engine so far. */
        val panicked: (Int) -> Unit = {},
        /** The doors of keys, commits and pages through [JniDoor] instead of JNA (the app's); the rest through JNA. */
        val jni: Boolean = false,
        /**
         * Where the doors that may run the sentence model run (keys, context, glide, ink, a context's read ahead), as
         * Kotlin's engine pins its decode and pickers to the kernel's cores.
         */
        val pin: CorePin = CorePin.NONE,
    )

    /** [Engines.Additions] with where its files lie, which the Rust engine opens itself: the merged dictionaries' and the tables' indexes. */
    class Added(val additions: Engines.Additions, val merged: File?, val indexes: File?)

    // the dictionaries' names and the merged dictionary read with them last; null with none, or none that opened
    private var mergedRead: Pair<String, RsMergedRef?>? = null

    // the merged dictionary's open threw last: its words unknown, as Kotlin's UserAdditions.mergedFailed
    private var mergedFailed = false

    // the additions the listener saves through: the last read, as Engines saves through the ones it read last
    private var added: Engines.Additions? = null

    private val listener = Listener()

    internal val rust: RustEngineInterface = open(
        listener,
        RsStart(
            userDir = parts.userDir?.path, installFile = parts.installFile?.path, appVersion = parts.appVersion,
            legacyFiles = parts.legacyFiles.map { it.path }, additions = rsAdditions(), background = parts.background,
            readsAhead = parts.between != null, simplifier = parts.simplifier, kernel = parts.kernel, kernelTested = parts.kernelTested, time = time(),
        ),
    )

    internal val jniDoor: JniDoor? = if (parts.jni) closedIfThrows { JniDoor(rust as RustEngine) } else null

    // no one holds an engine not made: closed here, else its writes would go on beside the next one's
    private inline fun <T> closedIfThrows(make: () -> T): T = try {
        make()
    } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
        closeUnmade()
        throw e
    }

    /**
     * The doors called (those an act calls back included) and the time spent inside the outermost ones so far, for
     * the boundary's cost; read on the engine's thread.
     */
    val doorStats: RsDoorStats get() = rust.doorStats()

    internal fun time(): Time {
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
        // opened here for its stamp only where the dictionaries changed (Kotlin's engine reopens it at every read of
        // the additions): a file that does not open is told once, not at every reload. One that threw stays unknown
        // till it opens, as Kotlin's (UserAdditions.unknown), carried as the additions unread
        val last = mergedRead
        val merged = if (last != null && last.first == a.dictionaries) {
            last.second
        } else {
            mergedFailed = false
            try {
                a.dictionary()?.let { file -> read.merged?.let { RsMergedRef(it.path, file.stamp) } }
            } catch (e: IOException) {
                parts.onError(e)
                mergedFailed = true
                null
            }
        }
        mergedRead = a.dictionaries to merged
        return RsAdditions(a.phrases, a.dictionaries, a.commonWords, a.rareChars, merged, read.indexes?.path, a.dictionaryStale, mergedFailed)
    }

    // the doors of the user's words and of typing: no engine, no answer
    private inline fun <T> door(call: () -> T): T = try {
        call()
    } catch (e: EngineException) {
        throw thrown(e)
    }

    // the settings: held by the binding till the engine is made, and by the host for the next one
    private inline fun configure(call: () -> Unit) = unopened({ parts.log(LOG_WARNING, "the engine's data did not open: ${it.message}") }, call)

    // [otherwise] with no engine (its data did not open, or it broke opening): the doors that need no data, which the
    // host calls where it catches nothing
    private inline fun <T> unopened(otherwise: (EngineException) -> T, call: () -> T): T = try {
        call()
    } catch (e: EngineException) {
        if (!e.unopened && !brokenBy(e)) throw thrown(e)
        otherwise(e)
    }

    /**
     * It panicked opening: every door fails after. Seen at the first door that answers so (the binding asked only
     * then: a JNA call a key would cost), read on any thread.
     */
    @Volatile
    override var broken: Boolean = false
        private set

    private fun brokenBy(e: EngineException): Boolean {
        if (e !is EngineException.Panic) return false
        if (!broken && handle(false) { rust.broken() }) {
            broken = true
            // told once, not at each door till the restart
            parts.panicked(panics)
        }
        return broken
    }

    // what the binding threw, as Kotlin's engine throws it; with this engine broken, what the host drops the key on
    internal fun thrown(e: EngineException): Exception = if (brokenBy(e)) EngineRemaking(e) else thrown(e, parts) { panics }

    // the handle let go ([awaitWrites]): what is read on other threads after it is what was read last
    @Volatile
    private var freed = false

    @Volatile
    private var panicsRead = 0

    /** Panics caught at the doors and on the engine's own threads; read on any thread, after the close too. */
    val panics: Int get() = handle(panicsRead) { rust.panics().toInt().also { panicsRead = it } }

    /** The files the engine has mapped so far, by name (G12's self-check); on the engine's thread. */
    val mapped: List<String> get() = door { rust.mapped() }

    /** [mapped] asked from another thread: answered on the engine's ([Parts.between]); null with none, or past [timeoutMillis]. */
    fun mappedFrom(timeoutMillis: Long): List<String>? = onItsThread(timeoutMillis) { mapped }

    /** The engine calls the open host's keys failed, by call and input method, asked as [mappedFrom]; null with no host. */
    fun hostFailuresFrom(timeoutMillis: Long): Map<String, Long>? = host?.let { h -> onItsThread(timeoutMillis) { h.failures() } }

    /** The host typing into this engine ([RustHostDoor.open] till its close). */
    @Volatile
    internal var host: RustHostDoor? = null

    private fun <T> onItsThread(timeoutMillis: Long, ask: () -> T): T? {
        val task = FutureTask(ask)
        try {
            (parts.between ?: return null).execute(task)
        } catch (_: RejectedExecutionException) {
            // the host stopped: no engine's thread to ask
            return null
        } catch (_: IllegalStateException) {
            return null
        }
        return runCatching { task.get(timeoutMillis, TimeUnit.MILLISECONDS) }.getOrNull()
    }

    /** The sentence model's kernel the engine runs (PORTABLE, MLAL, SDOT). */
    val kernel: String = closedIfThrows { rust.kernel() }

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
        // queued before the close, run after the handle was let go ([awaitWrites] on another thread)
        if (freed) return
        val more = try {
            unopened({ false }) { parts.pin.run { rust.readAhead(READ_SLICE_MICROS) } }
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            // closed meanwhile, or a panic already counted: the context is read at the next commit
            parts.log(1, "read ahead: ${e.message}")
            false
        }
        if (more) readAhead()
    }

    // one queued at a time
    private var warming = false

    // the input method the last context named, and those whose warm up has ended since the settings (run out, or
    // failed: made at first need instead): no door crossed for them again at each context (a JNA call a time)
    private var warmIm: String? = null
    private val warmed = HashSet<String>()

    // what the next keys would make (the engine itself after its start, the word index, the models, 笔画's order,
    // English's keys), made between keys a piece at a time, where Kotlin's engine warms them on a thread of its own
    private fun warmUp() {
        val between = parts.between ?: return
        if (warming) return
        warming = true
        try {
            between.execute(::warmSlice)
        } catch (e: RejectedExecutionException) {
            warming = false
            parts.log(1, "no warm up: ${e.message}")
        } catch (e: IllegalStateException) {
            warming = false
            parts.log(1, "no warm up: ${e.message}")
        }
    }

    private fun warmSlice() {
        warming = false
        if (freed) return
        val im = warmIm
        val more = try {
            // the models' pieces block a key as long as a decode does: on the cores a decode runs on
            unopened({ false }) { parts.pin.run { rust.warmUp() } }
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            // closed meanwhile, its data unopened, or a panic already counted: made at first need instead
            parts.log(1, "warm up: ${e.message}")
            false
        }
        if (more) warmUp() else if (im != null) warmed += im
    }

    /** [block] where [Parts.pin] puts the doors that may run the model: the Rust host's typing entries ([RustHostDoor.enterPinned]). */
    internal fun <T> pinned(block: () -> T): T = parts.pin.run(block)

    override fun onEvent(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?): Snapshot {
        val p = payload?.let(::rsAction)
        val s = door { parts.pin.run { jniDoor?.onEvent(time(), im, event, arg, learning, p) ?: rust.onEvent(time(), im, event, arg, learning, p) } }
        if (s.commit.isNotEmpty()) readAhead()
        return snapshotOf(s)
    }

    override fun candidates(im: String, from: Int, count: Int): List<Choice> = door { jniDoor?.candidates(im, from, count) ?: rust.candidates(im, from, count) }.map(::choiceOf)

    override fun offers(im: String, index: Int): Set<Offer> = offersOf(door { jniDoor?.offers(im, index) ?: rust.offers(im, index) })

    // the caller's own object, kept as Engines keeps it: equal settings leave the one held (LastTableKeyboard's ===)
    private var kept = EngineSettings()

    override var settings: EngineSettings
        get() = kept
        set(value) {
            if (value == kept) return
            configure { rust.setSettings(rsSettings(value)) }
            took(value)
        }

    /**
     * The settings the Rust host sent the engine itself, kept as if set here but not sent again: a later
     * `settings.copy(…)` then starts from them, not from the ones they replaced.
     */
    internal fun adopt(sent: RsSettings) {
        settingsOf(sent).takeIf { it != kept }?.let(::took)
    }

    private fun took(value: EngineSettings) {
        val hadOwnKeys = kept.ownKeyboard != null
        kept = value
        // the app reads a layout's own codes through these, as Engines' settings tell them
        if (value.ownKeyboard?.also(NineKeyLetters::inUse) == null && hadOwnKeys) NineKeyLetters.clearInUse()
        heldOf = null
        holdsNone = null
        // a model or keyboard of other settings has its own to warm
        warmed.clear()
    }

    init {
        try {
            // the getter's default is what the engine types with till the host's settings come
            configure { rust.setSettings(rsSettings(settings)) }
            warmUp()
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

    // what the host set, answered with no engine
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
        // a setting, held by the binding till the engine is made
        if (op is BackupOp.SetAuto) return unopened({ BackupResult() }) { learningResultOf(rust.learning(time(), im, rsLearningOp(op), null, null)) }
        if (op is LearningOp.UseHabits) habits = op.on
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
        // no engine: done nothing (UseHabits held above), which the pages say why of
        val result = try {
            unopened({ null }) { rust.learning(time(), im, rsLearningOp(op), shownBy, actBy) }
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            throw thrown ?: e
        }
        thrown?.let { throw it }
        if (result == null) return if (op is LearningOp.UseHabits) LearningResult.Done() else LearningResult.Unavailable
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
    ): Boolean = unopened({ return false }) {
        parts.pin.run {
            jniDoor?.context(time(), im, before, learning, cleared, started, after, selected, said)
                ?: rust.context(time(), im, before, learning, cleared, started, after, selected, said)
        }
    }.also {
        readAhead()
        // what this field's input method will want (笔画's order, English's keys), as Kotlin's engine warms at a field
        warmIm = im
        if (im !in warmed) warmUp()
    }

    override fun make(im: String) = door { if (jniDoor != null) jniDoor.make(time(), im) else rust.make(time(), im) }

    override fun ink(ink: Action.Ink, shown: Boolean, im: String) = door { parts.pin.run { if (jniDoor != null) jniDoor.ink(time(), rsAction(ink), shown, im) else rust.ink(time(), rsAction(ink), shown, im) } }

    override fun inkSent(ink: Action.Ink, im: String) = door { parts.pin.run { if (jniDoor != null) jniDoor.inkSent(time(), rsAction(ink), im) else rust.inkSent(time(), rsAction(ink), im) } }

    override fun glide(im: String, glide: Glide): Action.Glide? = glideOf(door { parts.pin.run { if (jniDoor != null) jniDoor.glide(time(), im, rsGlide(glide)) else rust.glide(time(), im, rsGlide(glide)) } }, glide)

    override val inkEnded: Int get() = unopened({ HandwritingSession.NO_PIECE }) { jniDoor?.inkEnded() ?: rust.inkEnded() }

    // asked at every key of a table: the one made last while the binding's answer and the roots are the same
    private var lastKeyboard: Triple<RsTableKeyboard, TableRoots?, TableKeyboard>? = null

    override fun tableKeyboard(im: String): TableKeyboard? {
        val k = unopened({ null }) { if (jniDoor != null) jniDoor.tableKeyboard(im) else rust.tableKeyboard(im) } ?: return null
        val roots = settings.tableMethodOf(im)?.second?.options?.roots
        lastKeyboard?.let { (rs, r, held) -> if (rs == k && r == roots) return held }
        val made = tableKeyboardOf(k, roots)
        // an equal one made anew keeps the one held (LastTableKeyboard's ===)
        return (lastKeyboard?.third?.takeIf { it == made } ?: made).also { lastKeyboard = Triple(k, roots, it) }
    }

    override fun tableKeys(im: String): Set<Char> = tableKeysOf(unopened({ return emptySet() }) { jniDoor?.tableKeys(im) ?: rust.tableKeys(im) })

    override fun withheld(text: String): Boolean = unopened({ false }) { jniDoor?.withheld(text) ?: rust.withheld(text) }

    override fun withheldOf(texts: List<String>): BooleanArray =
        unopened({ return BooleanArray(texts.size) }) { jniDoor?.withheldOf(texts) ?: rust.withheldOf(texts) }.toBooleanArray()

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

    // one map an engine, as Engines keeps it: the clipboard's search keeps its matcher by the map's identity, which a
    // new map each ask missed every time (all the readings across and the matcher made anew at each search opened)
    private val charReadings by lazy { charSyllablesOf(door { rust.charSyllables() }) }

    override fun charSyllables(): Map<Int, IntArray> = charReadings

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

    // a talk's homophones (the user's words, thousands) crossed once, not at each pick: the last ones' set, by identity
    private val pickLock = Any()
    private var picking: Pair<VoiceHomophones, RsVoiceSet>? = null

    override fun voicePick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String =
        door { rust.voicePickIn(voiceSet(homophones), text, before, blocked) }

    /** [homophones] as the voice talk (`RustVoiceRun`) takes them, the set [voicePick] asks of. */
    fun voiceSet(homophones: VoiceHomophones): RsVoiceSet = synchronized(pickLock) {
        picking?.takeIf { it.first === homophones }?.second
            ?: door { rust.voiceSet(rsHomophones(homophones)) }.also { picking = homophones to it }
    }

    override fun voiceStretches(texts: List<String>) = unopened({ }) { rust.voiceStretches(texts) }

    override fun voiceAlike(text: String): List<String> = door { rust.voiceAlike(text) }

    // posted by the service outside the key doors' latches: with no engine nothing to end
    override fun voiceSaid(text: String, before: String?, hinted: Boolean) = unopened({ }) { rust.voiceSaid(time(), text, before, hinted) }

    override fun voicePutIn(text: String): VoiceEdits.Reply =
        replyOf(unopened({ return VoiceEdits.Reply(open = false, ask = null) }) { rust.voicePutIn(time(), text) })

    override fun voiceConfirm(before: String?, after: String?): VoiceEdits.Ask? = unopened({ null }) { rust.voiceConfirm(time(), before, after) }?.let(::askOf)

    override fun voiceEditsEnd() = unopened({ }) { rust.voiceEditsEnd() }

    override fun voiceRemember(ask: VoiceEdits.Ask): Boolean = door { rust.voiceRemember(time(), rsAsk(ask)) }

    override fun voiceForget(ask: VoiceEdits.Ask) = door { rust.voiceForget(time(), rsAsk(ask)) }

    // what keep held last, by the texts' identity (voice's same 27 thousand characters at every talk), as LexiconFacade keeps it
    private var heldOf: Pair<Collection<String>, Set<String>>? = null

    // 生僻字屏蔽 off holds nothing back: no texts sent across, as LexiconFacade answers at once then
    private var holdsNone: Boolean? = null

    override fun rareHeld(texts: Collection<String>, keep: Boolean): Set<String> {
        if (holdsNone ?: door { rust.rareHoldsNone() }.also { holdsNone = it }) return emptySet()
        if (keep) heldOf?.let { (t, held) -> if (t === texts) return held }
        return door { rust.rareHeld(texts.toList()) }.toHashSet().also { if (keep) heldOf = texts to it }
    }

    override fun rareGrid(): RareGrid? = door { rust.rareGrid() }?.let(::rareGridOf)

    override fun englishWords(): List<UserWord> = door { rust.englishWords() }.map(::userWordOf)

    override fun addEnglishWord(text: String): Boolean = door { rust.addEnglishWord(time(), text) }

    override fun forgetEnglishWords(texts: Collection<String>) = door { rust.forgetEnglishWords(time(), texts.toList()) }

    override fun restoreEnglishCorrection(texts: Collection<String>) = door { rust.restoreEnglishCorrection(time(), texts.toList()) }

    // read whole, as WordImport reads them: in several calls each would be a batch of its own
    override fun importWords(lines: Sequence<String>, file: String): Engines.Imported =
        importedOf(door { rust.importWords(time(), lines.toList(), file) })

    override fun importBatches(): List<ImportLayer.Batch> = door { rust.importBatches() }.map(::batchOf)

    override fun dropImport(batch: Int): Int? = door { rust.dropImport(time(), batch) }?.toInt()

    override fun restoreImport(batch: Int): Boolean = door { rust.restoreImport(time(), batch) }

    override fun importedWords(batch: Int?): List<ImportLayer.Word> = door { rust.importedWords(batch) }.map { ImportLayer.Word(it.text, it.pinyin, it.batch) }

    override fun exportWords(): List<String> = door { rust.exportWords() }

    override fun reload() {
        heldOf = null
        holdsNone = null
        warmed.clear()
        val a = rsAdditions()
        unopened({ }) { rust.reload(time(), a) }
    }

    override fun close() {
        synchronized(pickLock) { picking = null }
        configure { rust.closeEngine() }
    }

    // the handle goes once its writes have, on the caller's thread: the binding frees all of the engine only on the
    // thread that made it, which a host restarted has ended (the rest, its core taken at the close, is little)
    @Synchronized
    override fun awaitWrites(timeoutMillis: Long): Boolean {
        if (freed) return true
        val done = rust.awaitWrites(timeoutMillis.coerceAtLeast(0).toULong())
        if (done) {
            panicsRead = rust.panics().toInt()
            freed = true
            jniDoor?.release()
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
                    ErrorKind.RESTORE_UNREADABLE -> RestoreStash.Unreadable(message)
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

