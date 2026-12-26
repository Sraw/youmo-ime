/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.editing.EditorKeyPolicy
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.editing.InputEditor
import org.fcitx.fcitx5.android.input.editing.NumberKind

/**
 * The keyboard's half of a field, the board crate's (lib/engine-rs/board: its `EditingSession`, `KeptCommits`,
 * `ArrowKeys`, `LastPosted`, `SettleWaiters`, `CodeInField` and `FieldPolicy`) through plain JNI (the ffi crate's
 * `board_door.rs`), reaching [editor] back through a [Port]. Main thread only: [checkThread] guards every entry. What the session tells is told after each call ([provisionalTaken],
 * [codeFellBack], [keptChanged], [keptWake]), never from inside one, where a call back into it would find it busy;
 * nor is a report the field makes from inside one handled there ([reported]).
 * Where the library does not load (said above the keyboard) text and deletions go straight to [editor], the rest is
 * nothing: a keyboard that cannot be made would crash at every field.
 */
@Suppress("TooManyFunctions")
class RustEditing internal constructor(private val editor: InputEditor, private val checkThread: () -> Unit, load: () -> Unit) {

    constructor(editor: InputEditor, checkThread: () -> Unit = {}) : this(editor, checkThread, JniDoor::load)

    /** What the composing text in the field is, and so how it leaves ([leaveComposition]). */
    enum class Kind { TEXT, PROVISIONAL, CODE }

    /** How a provisional composition left the field. */
    enum class Taken { AWAY, GONE, LEFT }

    sealed interface CursorUpdate {
        data object None : CursorUpdate

        /** The cursor moved with nothing composed: fcitx's panel belongs to where it was, so reset it. */
        data object ResetIfNotEmpty : CursorUpdate

        /** Move fcitx's preedit cursor unless [updateIndex] is stale; [lists]: a tap in the code, its syllable listed too. */
        data class MovePreeditCursor(val codePointPosition: Int, val lists: Boolean, val updateIndex: Int) : CursorUpdate

        /** The cursor left the composition, finished in place: a reset would commit fcitx's preedit at the new cursor. */
        data object FocusOutIn : CursorUpdate
    }

    /** What the Rust side calls, by these names and signatures (board_door.rs looks them up). */
    class Port internal constructor(private val editor: InputEditor) {
        /** The composing text now going in and how the app shows it (its spans, which do not cross). */
        internal var composing: FormattedText? = null
        internal var render: (FormattedText) -> CharSequence = { it.toString() }

        private var batches = 0

        /** Those a call left open by throwing [cause], which stays the one thrown. */
        @Suppress("TooGenericExceptionCaught")
        internal fun endBatches(cause: Throwable) {
            while (batches > 0) {
                try {
                    endBatch()
                } catch (e: Throwable) {
                    if (e !== cause) cause.addSuppressed(e)
                }
            }
        }

        internal var onPanic: () -> Unit = {}

        internal var clockMs: () -> Long = { System.nanoTime() / NANOS_PER_MS }

        fun isAvailable(): Boolean = editor.isAvailable
        fun commitText(text: String, newCursorPosition: Int): Boolean = editor.commitText(text, newCursorPosition)
        fun setComposingText(text: String, newCursorPosition: Int) =
            editor.setComposingText(composing?.takeIf { text.isNotEmpty() && it.toString() == text }?.let(render) ?: text, newCursorPosition)
        fun setSelection(start: Int, end: Int) = editor.setSelection(start, end)
        fun finishComposingText() = editor.finishComposingText()
        fun setComposingRegion(start: Int, end: Int) = editor.setComposingRegion(start, end)
        fun textBeforeCursor(length: Int): String? = editor.textBeforeCursor(length)?.toString()
        fun textAfterCursor(length: Int): String? = editor.textAfterCursor(length)?.toString()
        fun deleteSurroundingText(before: Int, after: Int, inCodePoints: Boolean) =
            editor.deleteSurroundingText(before, after, inCodePoints)
        fun beginBatch() {
            editor.beginBatch()
            batches++
        }
        fun endBatch() {
            batches--
            editor.endBatch()
        }
        fun composingRegion(): IntArray? = editor.composingRegion()?.let { intArrayOf(it.start, it.end) }
        fun clock(): Long = clockMs()
        fun log(error: Boolean, line: String) = if (error) CoreLog.e(line) else CoreLog.d { line }

        /** [trace]: the panic's message, place and backtrace. */
        fun panicked(trace: String) {
            onPanic()
            error("the field's code panicked: $trace")
        }
    }

    private val port = Port(editor)

    // at the first call, not with the service: by then the library is loaded off the main thread
    private val handle: Long by lazy {
        val failed = try {
            load()
            null
        } catch (e: LinkageError) {
            CoreLog.e("the field's library did not load: $e")
            e
        }
        // a Port method it does not find is thrown: not a library missing
        if (failed != null) NOT_LOADED else make(port).also { made -> Cleaner.getCleaner().register(this) { release(made) } }
    }
    private var busy = false

    // the main thread's alone, outside the lock: a call that is not a read must not come from another
    private val reports = ArrayDeque<() -> Unit>()
    private var reporting = false

    /** Told when a provisional composition is taken from the field by anything but its owner, and how. */
    var provisionalTaken: ((how: Taken) -> Unit)? = null

    /** The code was let go as text: it floats for the rest of the field's input. */
    var codeFellBack: (() -> Unit)? = null

    /** [keptLine] changed. */
    var keptChanged: (() -> Unit)? = null

    /** The platform's wake is to be set again. */
    var keptWake: (() -> Unit)? = null

    /** Told of each panic in it, thrown on as an IllegalStateException. */
    var panicked: () -> Unit by port::onPanic

    /**
     * Runs [handle], the service's whole answer to a report of the cursor: at once, or as the call it came inside ends.
     * On Android 10 to 13 a field of this app's own reports on the stack of the edit that moved its cursor. In the order
     * they came, each ended before the next; not posted, as an input start already queued would come before it.
     */
    fun reported(handle: () -> Unit) {
        reports.addLast(handle)
        if (!Thread.holdsLock(port)) runReports()
    }

    // one that throws keeps none behind it waiting: left, it would be answered over the next input start's cursor
    @Suppress("TooGenericExceptionCaught")
    private fun runReports(cause: Throwable? = null) {
        if (reporting) return
        var first = cause
        reporting = true
        while (true) {
            val report = reports.removeFirstOrNull() ?: break
            try {
                report()
            } catch (e: Throwable) {
                if (first == null) first = e else if (e !== first) first.addSuppressed(e)
            }
        }
        reporting = false
        if (cause == null && first != null) throw first
    }

    // [none]'s answer where the library did not load; [reads]: nothing is told or reported by it
    @Suppress("TooGenericExceptionCaught")
    private inline fun <T> entry(none: () -> T, reads: Boolean = false, block: () -> T): T {
        checkThread()
        if (handle == NOT_LOADED) return none()
        var told: IntArray? = null
        // one off the main thread waits instead of sharing the session
        val r = try {
            synchronized(port) {
                check(!busy) { "RustEditing called from inside its own call" }
                busy = true
                try {
                    block().also { if (!reads) told = events(handle) }
                } catch (e: Throwable) {
                    port.endBatches(e)
                    throw e
                } finally {
                    busy = false
                }
            }
        } catch (e: Throwable) {
            // one refused inside another call leaves them to that call
            if (!reads && !Thread.holdsLock(port)) runReports(cause = e)
            throw e
        }
        if (!reads) {
            told?.let(::tell)
            runReports()
        }
        return r
    }

    private fun tell(told: IntArray) {
        for (e in told) {
            when (e) {
                EVENT_TAKEN_AWAY -> provisionalTaken?.invoke(Taken.AWAY)
                EVENT_TAKEN_GONE -> provisionalTaken?.invoke(Taken.GONE)
                EVENT_TAKEN_LEFT -> provisionalTaken?.invoke(Taken.LEFT)
                EVENT_CODE_FELL_BACK -> codeFellBack?.invoke()
                EVENT_KEPT_SHOWN -> keptChanged?.invoke()
                EVENT_KEPT_WAKE -> keptWake?.invoke()
            }
        }
    }

    // internal for a test's unknown code, which panics
    internal fun op(code: Int, a: Long = 0, x: Long = 0, y: Long = 0, none: Long = 0): Long =
        entry({ none }) { call(handle, port, code, a, x, y) }

    private fun read(code: Int, none: Long = 0): Long = entry({ none }, reads = true) { call(handle, port, code, 0, 0, 0) }

    private fun flag(code: Int) = read(code) != 0L

    // -1 ends, as a field's that says none
    private fun range(code: Int) = read(code, none = -1).let { CursorRange(it.shr(32).toInt(), it.toInt()) }

    private fun Boolean.bit() = if (this) 1L else 0L

    val provisional: Boolean get() = flag(OP_PROVISIONAL)
    val codeInField: Boolean get() = flag(OP_CODE_IN_FIELD)
    val kind: Kind get() = Kind.entries[read(OP_KIND).toInt()]

    /** Counts cursor reports so a job queued for one acts only if still the last; never reset. Read on any thread. */
    @Volatile
    var cursorUpdateIndex: Int = 0
        private set

    /** A “ fcitx counts open was left by the last report with nothing composed: fcitx would make the next quote ”. */
    val quoteLeftOpen: Boolean get() = flag(OP_QUOTE_LEFT_OPEN)

    val hasComposingText: Boolean get() = flag(OP_HAS_COMPOSING_TEXT)

    /** The range held as composing text, in editor coordinates; a copy. */
    val composing: CursorRange get() = range(OP_COMPOSING)

    /** Where a commit lands now (cursor, or the code it replaces); null over voice's or English's composing text. */
    val commitStart: Int? get() = read(OP_COMMIT_START, none = Long.MIN_VALUE).takeIf { it != Long.MIN_VALUE }?.toInt()

    /** A URL's or an email's field, its completion after the code the app's. */
    var inlineCompletion: Boolean
        get() = flag(OP_INLINE_COMPLETION)
        set(value) {
            op(OP_SET_INLINE_COMPLETION, value.bit())
        }

    fun judgeCommit() {
        op(OP_JUDGE_COMMIT)
    }

    fun leaveComposition(fallBack: Boolean = false) {
        op(OP_LEAVE_COMPOSITION, fallBack.bit())
    }

    fun codeRestarted(again: Boolean) {
        op(OP_CODE_RESTARTED, again.bit())
    }

    fun provisionalRestarted(sameField: Boolean, selStart: Int, selEnd: Int) {
        op(OP_PROVISIONAL_RESTARTED, sameField.bit(), selStart.toLong(), selEnd.toLong())
    }

    fun resetComposingState() {
        op(OP_RESET_COMPOSING_STATE)
    }

    fun finishComposition() {
        op(OP_FINISH_COMPOSITION)
    }

    fun deleteSelection() {
        op(OP_DELETE_SELECTION)
    }

    fun applySelectionOffset(offsetStart: Int, offsetEnd: Int = 0) {
        op(OP_APPLY_SELECTION_OFFSET, offsetStart.toLong(), offsetEnd.toLong())
    }

    fun select(start: Int, end: Int) {
        op(OP_SELECT, start.toLong(), end.toLong())
    }

    fun selectFrom(anchor: Int, head: Int) {
        op(OP_SELECT_FROM, anchor.toLong(), head.toLong())
    }

    fun cancelSelection() {
        op(OP_CANCEL_SELECTION)
    }

    fun deleteSurrounding(before: Int, after: Int, inCodePoints: Boolean) {
        entry({ editor.deleteSurroundingText(before, after, inCodePoints) }) {
            call(handle, port, OP_DELETE_SURROUNDING, before.toLong(), after.toLong(), inCodePoints.bit())
        }
    }

    fun onCursorUpdate(newSelStart: Int, newSelEnd: Int, candidatesStart: Int, candidatesEnd: Int): CursorUpdate {
        // before the call, which may wait for the app: a job queued for the report before is stale from here
        val index = cursorUpdateIndex + 1
        cursorUpdateIndex = index
        val u = entry({ IntArray(2) }) { cursorUpdate(handle, port, newSelStart, newSelEnd, candidatesStart, candidatesEnd) }
        return when (u[0]) {
            1 -> CursorUpdate.ResetIfNotEmpty
            2, 4 -> CursorUpdate.MovePreeditCursor(u[1], lists = u[0] == 4, index)
            3 -> CursorUpdate.FocusOutIn
            else -> CursorUpdate.None
        }
    }

    /** Writes the code into the field ([Kind.CODE]), or false and it floats ([codeFellBack] told if it was let go). */
    fun writeCode(text: FormattedText, render: (FormattedText) -> CharSequence = { it.toString() }): Boolean =
        compose(CODE_WRITE, text, render)

    /**
     * Puts the code typed (null for none) in the field where [inField] (编码行 输入框里) and the field take it, else
     * takes it out to float over the keyboard: decided as a code starts, kept till it ends, field to strip only.
     */
    fun placeCode(code: FormattedText?, inField: Boolean, render: (FormattedText) -> CharSequence = { it.toString() }) {
        if (code == null) op(OP_PLACE_NONE) else compose(if (inField) CODE_PLACE_IN_FIELD else CODE_PLACE, code, render)
    }

    /** For [placeCode]; [restarting] (the screen turned, the app restarting): a field that let the code down once may be this one. */
    fun codeStartsInput(traits: EditorTraits, restarting: Boolean) =
        entry({}) { codeStarts(handle, port, traitsOf(traits), if (restarting) START_RESTARTING else START_INPUT) }

    /** A browser's may differ from input's start: the later is kept. */
    fun codeStartsInputView(traits: EditorTraits) = entry({}) { codeStarts(handle, port, traitsOf(traits), START_VIEW) }

    fun codeFinishesInput() {
        op(OP_CODE_FINISHES_INPUT)
    }

    /** Shows fcitx's preedit [text] and predicts the cursor. */
    fun updateComposingText(
        text: FormattedText,
        provisional: Boolean = false,
        render: (FormattedText) -> CharSequence = { it.toString() },
    ) {
        compose(if (provisional) CODE_PROVISIONAL else CODE_UPDATE, text, render)
    }

    private fun compose(code: Int, text: FormattedText, render: (FormattedText) -> CharSequence): Boolean {
        return entry({ false }) {
            port.composing = text
            port.render = render
            try {
                composed(handle, port, code, text.strings, text.flags, text.cursor)
            } finally {
                port.composing = null
                port.render = { it.toString() }
            }
        }
    }

    /** Commits [text]; answers what went in. */
    fun commitText(text: String, cursor: Int = -1): String =
        textOp(TEXT_COMMIT, text, cursor) { text.takeIf { editor.commitText(it, 1) } }.orEmpty()

    /** Replaces [before]/[after] units around the cursor with [text] in one change the editor sees whole. */
    fun replaceAround(before: Int, after: Int, text: String, cursor: Int = -1) {
        textOp(TEXT_REPLACE_AROUND, text, before, after, cursor) {
            editor.deleteSurroundingText(before, after, false)
            text.takeIf { editor.commitText(it, 1) }
        }
    }

    /** A read before the cursor without the code in it: the engine's context never includes the code. */
    fun beforeCode(before: CharSequence?): CharSequence? = before?.toString().let { textOp(TEXT_BEFORE_CODE, it) { it } }

    fun afterCode(after: CharSequence?): CharSequence? = after?.toString().let { textOp(TEXT_AFTER_CODE, it) { it } }

    fun backspace(traits: EditorTraits): Boolean = entry({ false }) { backspace(handle, port, traitsOf(traits)) }

    private fun textOp(code: Int, text: String?, a: Int = 0, x: Int = 0, y: Int = 0, none: () -> String? = { null }): String? =
        entry(none) { text(handle, port, code, text, a, x, y) }

    /** The cursor as reported and predicted: the session's `CursorTracker`. */
    val selection = Selection()

    inner class Selection internal constructor() {
        val latest: CursorRange get() = range(OP_LATEST)
        val current: CursorRange get() = range(OP_CURRENT)
        val settled: Boolean get() = flag(OP_SETTLED)
        val changes: Int get() = op(OP_CHANGES).toInt()

        fun resetTo(start: Int, end: Int = start) {
            op(OP_RESET_TO, start.toLong(), end.toLong())
        }

        fun startInput(again: Boolean, initialStart: Int, initialEnd: Int) {
            op(OP_START_INPUT, again.bit(), initialStart.toLong(), initialEnd.toLong())
        }
    }

    /** Whether each commit went in: the session's `CommitCheck`. */
    val commits = Commits()

    inner class Commits internal constructor() {
        var on: Boolean
            get() = flag(OP_COMMITS_ON)
            set(value) {
                op(OP_SET_COMMITS_ON, value.bit())
            }

        /** Its milliseconds, the kept commits' too. */
        var clock: () -> Long
            get() = port.clockMs
            set(value) {
                port.clockMs = value
            }

        /** The field was changed past the session (a key sent, a menu's action): [putIn] takes nothing back past it either. */
        fun moved() {
            op(OP_COMMITS_MOVED)
        }

        fun forget() {
            op(OP_COMMITS_FORGET)
        }
    }

    /** The pairs typed (the host's auto-pairs). */
    val pairs = Pairs()

    inner class Pairs internal constructor() {
        val quoteOpen: Boolean get() = flag(OP_QUOTE_OPEN)

        fun backspace() {
            op(OP_PAIRS_BACKSPACE)
        }

        fun forget() {
            op(OP_PAIRS_FORGET)
        }

        fun committed(text: String, cursor: Int, start: Int) {
            textOp(TEXT_PAIRS_COMMITTED, text, cursor, start)
        }

        /** True when [text] went in paired or stepped over a closer. */
        fun type(text: String): Boolean = textOp(TEXT_TYPE, text) != null
    }

    /** What did not go into the field, kept to be written again: the session's `KeptCommits`. */
    val kept = Kept()

    inner class Kept internal constructor() {
        /** Ms on the commits' clock to [tick] at; Long.MAX_VALUE for none. */
        val wakeAt: Long get() = op(OP_KEPT_WAKE_AT, none = Long.MAX_VALUE)

        /** The end of what was kept, "…" before it when cut; null with nothing kept. */
        val shown: String? get() = textOp(TEXT_KEPT_SHOWN, null)

        fun tick(nowMs: Long, started: Boolean) {
            op(OP_KEPT_TICK, nowMs, started.bit())
        }

        fun write(started: Boolean) {
            op(OP_KEPT_WRITE, 0, started.bit())
        }

        fun writeBeforeCommit(started: Boolean) {
            op(OP_KEPT_WRITE_BEFORE_COMMIT, 0, started.bit())
        }

        fun cancel() {
            op(OP_KEPT_CANCEL)
        }

        fun changed() {
            op(OP_KEPT_CHANGED)
        }
    }

    /** The arrow keys over [selection]: the session's `ArrowKeys`, the text read through the field. */
    val arrows = Arrows()

    inner class Arrows internal constructor() {
        fun onArrow(traits: EditorTraits, direction: EditorKeyPolicy.Direction): EditorKeyPolicy.ArrowAction {
            val right = direction == EditorKeyPolicy.Direction.Right
            val p = entry({ Long.MIN_VALUE }) { arrow(handle, port, traitsOf(traits), right) }
            return if (p == Long.MIN_VALUE) EditorKeyPolicy.ArrowAction.SendKey else EditorKeyPolicy.ArrowAction.MoveCursor(p.toInt())
        }

        fun cursorReported(start: Int, end: Int) {
            op(OP_ARROWS_CURSOR_REPORTED, start.toLong(), end.toLong())
        }

        fun forget() {
            op(OP_ARROWS_FORGET)
        }
    }

    /** What may be done with the field's text: the board's `FieldPolicy`. */
    val policy = Policy()

    inner class Policy internal constructor() {
        /** Nothing paired or spoken. Read on any thread. */
        @Volatile
        var password = false
            private set

        /** Nothing read for the engine or [written]; a [password] too. Read on any thread. */
        @Volatile
        var sensitive = false
            private set

        /** Whether it is another field; the same one again (a WebView restart, back from another app) is checked by the context. */
        fun focusAnother(name: String, password: Boolean, sensitive: Boolean): Boolean {
            val hidden = (if (password) 1L else 0L) or (if (sensitive) 2L else 0L)
            // without the library as hidden as it says it is
            val none = FOCUS_ANOTHER or (if (password) FOCUS_PASSWORD else 0) or (if (password || sensitive) FOCUS_SENSITIVE else 0)
            val focus = entry({ none }) { policy(handle, port, POLICY_FOCUS, name, hidden, 0) }
            this.password = focus and FOCUS_PASSWORD != 0
            this.sensitive = focus and FOCUS_SENSITIVE != 0
            return focus and FOCUS_ANOTHER != 0
        }

        /** fcitx resets the session it activates, leaving its journal unverified, so the field is told anew; not with no field focused. */
        fun inputMethodChanged(im: String): Boolean = entry({ 0 }) { policy(handle, port, POLICY_INPUT_METHOD, im, 0, 0) } != 0

        fun finish() {
            op(OP_POLICY_FINISH)
            password = false
            sensitive = false
        }

        /** Not in a password, a raw-key editor, or a phone field (a dialler formats as typed). */
        fun pairs(autoPairs: Boolean, rawKeys: Boolean, phone: Boolean): Boolean =
            op(OP_POLICY_PAIRS, autoPairs.bit(), rawKeys.bit(), phone.bit()) != 0L

        /**
         * The engine's context, null with no field focused; [before] and [after] each read once, here and not through
         * the port as they may call back ([beforeCode]), and not at all where [sensitive].
         */
        fun told(before: () -> CharSequence?, after: () -> CharSequence?, started: Boolean = false, selected: Boolean = false): Action.Context? {
            val reads = op(OP_POLICY_READS)
            if (reads == READS_NO_FIELD) return null
            val read = if (reads == READS_FIELD) before()?.toString() else null
            val following = if (reads == READS_FIELD) after()?.toString() else null
            val flags = IntArray(1)
            val context = entry({ null }) { told(handle, port, read, following, flags) } ?: return null
            return Action.Context(
                before = context,
                cleared = flags[0] and TOLD_CLEARED != 0,
                host = true,
                started = started,
                after = following,
                selected = selected,
                said = flags[0] and TOLD_SAID != 0,
            )
        }
    }

    /** Whether what was written in each field is there still, for [Policy.told]'s cleared: the board's `FieldWritten`. */
    val written = Written()

    inner class Written internal constructor() {
        /** The cursor after its first [cursor] units ([text]'s end for -1). */
        fun committed(text: String, cursor: Int = -1) {
            entry<Unit>({}) { policy(handle, port, POLICY_COMMITTED, text, 0, cursor) }
        }

        fun deleted(codePoints: Int) {
            op(OP_WRITTEN_DELETED, codePoints.toLong())
        }

        /** The selection, or the code point before the cursor. */
        fun backspace(start: Int, end: Int) {
            op(OP_WRITTEN_BACKSPACE, start.toLong(), end.toLong())
        }

        /** Of unknown length: nothing is known to be left. */
        fun cut() {
            op(OP_WRITTEN_CUT)
        }
    }

    /** The field text is put in over the engine ([putIn]): the service's. */
    interface PostedField {
        /** Before the cursor is not read. */
        val sensitive: Boolean

        /** Takes keys and text, holds none of it. */
        val terminal: Boolean get() = false

        /** [inCodePoints] false: UTF-16 units. */
        fun delete(count: Int, inCodePoints: Boolean)

        fun commit(text: String)
    }

    /** [text] in place of [replacing] before the cursor, if there; what it put in is known to the next till [forgetPosted] or [Commits.moved]. */
    fun putIn(replacing: String, text: String, field: PostedField) {
        val sensitive = field.sensitive
        val terminal = field.terminal
        val back = entry({ 0 }) { takeBack(handle, port, replacing, sensitive, terminal) }
        if (back != 0) field.delete(back / 2, inCodePoints = back % 2 == 1)
        field.commit(text)
        textOp(TEXT_POSTED, text)
    }

    /** A paste into a password maybe: not kept past its field. */
    fun forgetPosted() {
        op(OP_FORGET_POSTED)
    }

    /** Blocks each run once [selection] settles or at its time-out: the board's `SettleWaiters`. */
    val settle = Settle()

    inner class Settle internal constructor() {
        private val blocks = HashMap<Int, () -> Unit>()
        private var key = 0

        /** Uptime ms the platform is to [tick] at; Long.MAX_VALUE for none. */
        val wakeAt: Long get() = op(OP_SETTLE_WAKE_AT, none = Long.MAX_VALUE)

        fun add(nowMs: Long, timeoutMs: Long, block: () -> Unit) {
            blocks[++key] = block
            run(op(OP_SETTLE_ADD, nowMs, timeoutMs, key.toLong(), none = key.toLong()))
        }

        /** None run later. */
        fun drop() {
            op(OP_SETTLE_DROP)
            blocks.clear()
        }

        fun wake() {
            entry({ null }) { woken(handle, port) }?.forEach { run(op(OP_SETTLE_TAKE, it.toLong(), none = NO_KEY)) }
        }

        fun tick(nowMs: Long) {
            while (run(op(OP_SETTLE_DUE, nowMs, none = NO_KEY))) Unit
        }

        private fun run(key: Long): Boolean {
            if (key == NO_KEY) return false
            blocks.remove(key.toInt())?.invoke()
            return true
        }
    }

    companion object {
        private const val NO_KEY = -1L
        private const val NANOS_PER_MS = 1_000_000L
        private const val NOT_LOADED = 0L

        // board_door.rs's event codes
        private const val EVENT_TAKEN_AWAY = 0
        private const val EVENT_TAKEN_GONE = 1
        private const val EVENT_TAKEN_LEFT = 2
        private const val EVENT_CODE_FELL_BACK = 3
        private const val EVENT_KEPT_SHOWN = 4
        private const val EVENT_KEPT_WAKE = 5

        // board_door.rs's op codes
        private const val OP_PROVISIONAL = 0
        private const val OP_CODE_IN_FIELD = 1
        private const val OP_KIND = 2
        private const val OP_QUOTE_LEFT_OPEN = 4
        private const val OP_HAS_COMPOSING_TEXT = 5
        private const val OP_COMPOSING = 6
        private const val OP_COMMIT_START = 7
        private const val OP_JUDGE_COMMIT = 8
        private const val OP_LEAVE_COMPOSITION = 9
        private const val OP_CODE_RESTARTED = 10
        private const val OP_PROVISIONAL_RESTARTED = 11
        private const val OP_RESET_COMPOSING_STATE = 12
        private const val OP_FINISH_COMPOSITION = 13
        private const val OP_DELETE_SELECTION = 14
        private const val OP_APPLY_SELECTION_OFFSET = 15
        private const val OP_SELECT = 16
        private const val OP_SELECT_FROM = 17
        private const val OP_CANCEL_SELECTION = 18
        private const val OP_DELETE_SURROUNDING = 19
        private const val OP_INLINE_COMPLETION = 20
        private const val OP_SET_INLINE_COMPLETION = 21
        private const val OP_LATEST = 30
        private const val OP_CURRENT = 31
        private const val OP_SETTLED = 32
        private const val OP_CHANGES = 33
        private const val OP_RESET_TO = 34
        private const val OP_START_INPUT = 35
        private const val OP_COMMITS_MOVED = 40
        private const val OP_COMMITS_FORGET = 41
        private const val OP_COMMITS_ON = 42
        private const val OP_SET_COMMITS_ON = 43
        private const val OP_QUOTE_OPEN = 50
        private const val OP_PAIRS_BACKSPACE = 51
        private const val OP_PAIRS_FORGET = 52
        private const val OP_KEPT_WAKE_AT = 60
        private const val OP_KEPT_TICK = 61
        private const val OP_KEPT_WRITE = 62
        private const val OP_KEPT_WRITE_BEFORE_COMMIT = 63
        private const val OP_KEPT_CANCEL = 64
        private const val OP_KEPT_CHANGED = 65
        private const val OP_ARROWS_FORGET = 70
        private const val OP_ARROWS_CURSOR_REPORTED = 71

        private const val OP_FORGET_POSTED = 72
        private const val OP_SETTLE_WAKE_AT = 80
        private const val OP_SETTLE_ADD = 81
        private const val OP_SETTLE_DROP = 82
        private const val OP_SETTLE_TAKE = 83
        private const val OP_SETTLE_DUE = 84
        private const val OP_PLACE_NONE = 90
        private const val OP_CODE_FINISHES_INPUT = 91
        private const val OP_POLICY_FINISH = 100
        private const val OP_POLICY_READS = 101
        private const val OP_POLICY_PAIRS = 102
        private const val OP_WRITTEN_DELETED = 103
        private const val OP_WRITTEN_BACKSPACE = 104
        private const val OP_WRITTEN_CUT = 105

        private const val READS_NO_FIELD = 0L
        private const val READS_FIELD = 2L

        private const val POLICY_FOCUS = 0
        private const val POLICY_INPUT_METHOD = 1
        private const val POLICY_COMMITTED = 2

        private const val FOCUS_ANOTHER = 1
        private const val FOCUS_PASSWORD = 2
        private const val FOCUS_SENSITIVE = 4

        private const val TOLD_CLEARED = 1
        private const val TOLD_SAID = 2

        private const val START_INPUT = 0
        private const val START_RESTARTING = 1
        private const val START_VIEW = 2

        private const val TEXT_COMMIT = 0
        private const val TEXT_REPLACE_AROUND = 1
        private const val TEXT_PAIRS_COMMITTED = 2
        private const val TEXT_BEFORE_CODE = 3
        private const val TEXT_AFTER_CODE = 4
        private const val TEXT_KEPT_SHOWN = 5
        private const val TEXT_TYPE = 6
        private const val TEXT_POSTED = 7

        private const val CODE_WRITE = 0
        private const val CODE_UPDATE = 1
        private const val CODE_PROVISIONAL = 2
        private const val CODE_PLACE = 3
        private const val CODE_PLACE_IN_FIELD = 4

        /** board_door.rs' Key: past any action id. */
        private const val RETURN_SENDS_KEY = 1L shl 32

        /** What Enter does in a field of [traits]; a plain Enter where the library did not load. */
        fun onReturn(traits: EditorTraits): EditorKeyPolicy.ReturnAction {
            val action = try {
                JniDoor.load()
                returnAction(traitsOf(traits))
            } catch (e: LinkageError) {
                CoreLog.e("the field's library did not load: $e")
                Long.MIN_VALUE
            }
            return if (action == Long.MIN_VALUE) EditorKeyPolicy.ReturnAction.SendEnter else EditorKeyPolicy.ReturnAction.PerformEditorAction(action.toInt())
        }

        /** 回车键直接发送 in [packageName]'s field of [traits]: null keeps [onReturn]'s, as where the library did not load. */
        fun returnSends(traits: EditorTraits, packageName: String): EditorKeyPolicy.ReturnSend? {
            val send = try {
                JniDoor.load()
                returnSends(traitsOf(traits), packageName)
            } catch (e: LinkageError) {
                CoreLog.e("the field's library did not load: $e")
                Long.MIN_VALUE
            }
            return when (send) {
                Long.MIN_VALUE -> null
                RETURN_SENDS_KEY -> EditorKeyPolicy.ReturnSend.Key
                else -> EditorKeyPolicy.ReturnSend.Action(send.toInt())
            }
        }

        /** Whether long-press Return's 换行 breaks the line itself in a field of [traits], else taps Return; Return where the library did not load. */
        fun newlineCommits(traits: EditorTraits): Boolean = try {
            JniDoor.load()
            newlineCommits(traitsOf(traits))
        } catch (e: LinkageError) {
            CoreLog.e("the field's library did not load: $e")
            false
        }

        /** board_door.rs's `traits`: the flags from the lowest bit, the number's kind (-1 none), the two actions. */
        internal fun traitsOf(t: EditorTraits): IntArray {
            val flags = listOf(
                t.isRawKeyInput, t.isUri, t.isEmail, t.isPassword, t.isNumber, t.isSearch, t.isSensitive,
                t.acceptsDeleteSurrounding, t.noEnterAction, t.sends, t.isMultiLine, t.showsLines, t.isShortMessage,
                t.isPlainText, t.noSuggestions, t.takesContent,
            ).foldIndexed(0) { i, f, on -> if (on) f or (1 shl i) else f }
            val number = when (t.number) {
                NumberKind.NUMBER -> 0
                NumberKind.PHONE -> 1
                NumberKind.DATETIME -> 2
                null -> -1
            }
            return intArrayOf(flags, number, t.customActionId ?: Int.MIN_VALUE, t.imeAction ?: Int.MIN_VALUE)
        }

        @JvmStatic private external fun make(port: Port): Long

        @JvmStatic private external fun release(handle: Long)

        @JvmStatic private external fun events(handle: Long): IntArray?

        @JvmStatic private external fun call(handle: Long, port: Port, code: Int, a: Long, x: Long, y: Long): Long

        @JvmStatic private external fun text(handle: Long, port: Port, code: Int, text: String?, a: Int, x: Int, y: Int): String?

        @JvmStatic private external fun composed(handle: Long, port: Port, code: Int, strings: Array<String>, flags: IntArray, cursor: Int): Boolean

        @JvmStatic private external fun cursorUpdate(handle: Long, port: Port, start: Int, end: Int, composingStart: Int, composingEnd: Int): IntArray

        @JvmStatic private external fun takeBack(handle: Long, port: Port, replacing: String, sensitive: Boolean, terminal: Boolean): Int

        @JvmStatic private external fun woken(handle: Long, port: Port): IntArray?

        @JvmStatic private external fun backspace(handle: Long, port: Port, traits: IntArray): Boolean

        @JvmStatic private external fun arrow(handle: Long, port: Port, traits: IntArray, right: Boolean): Long

        @JvmStatic private external fun codeStarts(handle: Long, port: Port, traits: IntArray, code: Int)

        @JvmStatic private external fun returnAction(traits: IntArray): Long

        @JvmStatic private external fun newlineCommits(traits: IntArray): Boolean

        @JvmStatic private external fun returnSends(traits: IntArray, packageName: String): Long

        @JvmStatic private external fun policy(handle: Long, port: Port, code: Int, text: String, a: Long, x: Int): Int

        @JvmStatic private external fun told(handle: Long, port: Port, before: String?, after: String?, out: IntArray): String?
    }
}
