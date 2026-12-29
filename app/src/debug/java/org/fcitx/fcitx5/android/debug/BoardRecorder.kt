/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.debug

import android.content.SharedPreferences
import android.content.res.Configuration
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.ExtractedTextRequest
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputConnectionWrapper
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.BoardLog
import org.fcitx.fcitx5.android.input.InputView
import org.fcitx.fcitx5.android.input.board.BoardDump
import org.fcitx.fcitx5.android.input.board.BoardDump.Kind
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.pack.PackKind
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.zip.CRC32

/**
 * Writes what [BoardLog] is told as a [BoardDump] from [start] (the uptime clock's ms) till [stop]: the settings as
 * they are and as they change, the fields, every touch on the input view, the actions, replies, edits and reports.
 */
class BoardRecorder(private val prefs: SharedPreferences, config: Configuration, private val start: Long = SystemClock.uptimeMillis()) : BoardLog.Sink {

    private val display = BoardDump.Display(
        config.screenWidthDp, config.screenHeightDp, config.densityDpi, config.orientation == Configuration.ORIENTATION_LANDSCAPE,
    )
    private val startPrefs = prefs.all.toSortedMap().filterKeys { it !in RUNTIME }.map { (k, v) -> BoardDump.Pref(0, k, v) }
    private val lines = mutableListOf<BoardDump.Line>()
    private val packs = PackKind.entries.filter { PackStore.ready(it) }.map { it.id }

    // kept here: SharedPreferences holds its listeners weakly
    private val prefsListener = SharedPreferences.OnSharedPreferenceChangeListener { p, key ->
        if (key != null && key !in RUNTIME) add(BoardDump.Pref(now(), key, p.all[key]))
    }

    init {
        prefs.registerOnSharedPreferenceChangeListener(prefsListener)
    }

    private fun now() = SystemClock.uptimeMillis() - start

    // a recording left running keeps no more than this, and says so at stop
    private var tooLong = false

    private fun add(line: BoardDump.Line) = synchronized(lines) {
        if (lines.size >= MAX_LINES) {
            lines.clear()
            tooLong = true
        }
        if (!tooLong) lines += line
    }

    private fun said(kind: Kind, text: String) = add(BoardDump.Said(now(), kind, text))

    private var lastView: BoardDump.View? = null
    private var canvases: List<KeyboardCanvasView> = emptyList()
    private val at = IntArray(2)
    private val viewAt = IntArray(2)

    override fun touch(view: InputView, ev: MotionEvent) {
        val t = ev.eventTime - start
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) {
            view.getLocationInWindow(viewAt)
            val keys = view.keyboardView.let { k ->
                k.getLocationInWindow(at)
                BoardDump.Box(at[0] - viewAt[0], at[1] - viewAt[1], at[0] - viewAt[0] + k.width, at[1] - viewAt[1] + k.height)
            }
            val v = BoardDump.View(t, view.width, view.height, keys)
            if (v.copy(t = 0) != lastView?.copy(t = 0)) add(v)
            lastView = v
            canvases = canvasesIn(view)
        }
        val action = when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> BoardDump.Action.DOWN
            MotionEvent.ACTION_UP -> BoardDump.Action.UP
            MotionEvent.ACTION_MOVE -> BoardDump.Action.MOVE
            MotionEvent.ACTION_POINTER_DOWN -> BoardDump.Action.POINTER_DOWN
            MotionEvent.ACTION_POINTER_UP -> BoardDump.Action.POINTER_UP
            MotionEvent.ACTION_CANCEL -> BoardDump.Action.CANCEL
            else -> return
        }
        val pointers = (0 until ev.pointerCount).map { i ->
            val x = ev.getX(i)
            val y = ev.getY(i)
            BoardDump.Pointer(ev.getPointerId(i), x, y, spot(view, x, y))
        }
        // the moves Android batched in, which a glide reads too
        val history = (0 until ev.historySize).map { h ->
            BoardDump.Sample(ev.getHistoricalEventTime(h) - start, (0 until ev.pointerCount).flatMap { i -> listOf(ev.getHistoricalX(i, h), ev.getHistoricalY(i, h)) })
        }
        add(BoardDump.Touch(t, action, ev.actionIndex, pointers, history))
    }

    // the key under a point of the input view, in the first canvas showing one there
    private fun spot(view: InputView, x: Float, y: Float): BoardDump.KeySpot? {
        view.getLocationInWindow(viewAt)
        return canvases.firstNotNullOfOrNull { c -> c.takeIf { it.isShown }?.let { spot(it, x, y) } }
    }

    private fun spot(c: KeyboardCanvasView, x: Float, y: Float): BoardDump.KeySpot? {
        c.getLocationInWindow(at)
        val cx = x - (at[0] - viewAt[0])
        val cy = y - (at[1] - viewAt[1])
        val k = c.keyAt(cx, cy)?.takeIf { cx >= 0 && cy >= 0 && cx < c.width && cy < c.height } ?: return null
        val b = k.bounds
        val w = b.right - b.left
        val h = b.bottom - b.top
        if (w <= 0 || h <= 0) return null
        return BoardDump.KeySpot(k.id, k.copy, ((cx - b.left) / w).toFloat(), ((cy - b.top) / h).toFloat())
    }

    private fun canvasesIn(v: View): List<KeyboardCanvasView> = when (v) {
        is KeyboardCanvasView -> listOf(v)
        is ViewGroup -> (0 until v.childCount).flatMap { canvasesIn(v.getChildAt(it)) }
        else -> emptyList()
    }

    override fun action(action: KeyAction, source: KeyActionListener.Source) =
        said(Kind.ACT, (if (source == KeyActionListener.Source.Popup) "popup " else "") + text(action))

    override fun reply(event: HostEvent) {
        text(event)?.let { said(Kind.REPLY, it) }
    }

    override fun started(info: EditorInfo, restarting: Boolean, im: String, enabled: List<String>, open: InputConnection?) {
        // a field opened before the recording: its text as it is now, not as it was when it opened
        val sel = open?.let { runCatching { it.getExtractedText(ExtractedTextRequest(), 0) }.getOrNull() }
            ?.let { (it.selectionStart + it.startOffset) to (it.selectionEnd + it.startOffset) }
        val (before, after) = when {
            // a tester's own password is no case's text
            CapabilityFlags.isPassword(info) -> "" to ""
            open != null -> open.getTextBeforeCursor(CONTEXT, 0)?.toString().orEmpty() to open.getTextAfterCursor(CONTEXT, 0)?.toString().orEmpty()
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ->
                info.getInitialTextBeforeCursor(CONTEXT, 0)?.toString().orEmpty() to info.getInitialTextAfterCursor(CONTEXT, 0)?.toString().orEmpty()
            else -> "" to ""
        }
        add(
            BoardDump.Field(
                now(), info.inputType, info.imeOptions, info.packageName.orEmpty(), before, after,
                sel?.first ?: info.initialSelStart, sel?.second ?: info.initialSelEnd, im, restarting, enabled,
            ),
        )
    }

    override fun selection(oldStart: Int, oldEnd: Int, newStart: Int, newEnd: Int, candidatesStart: Int, candidatesEnd: Int) =
        said(Kind.SEL, "$oldStart,$oldEnd $newStart,$newEnd $candidatesStart,$candidatesEnd")

    @Volatile
    private var wrapped: Pair<InputConnection, InputConnection>? = null

    override fun connection(ic: InputConnection): InputConnection {
        wrapped?.let { (base, wrapper) -> if (base === ic) return wrapper }
        return Edits(ic).also { wrapped = ic to it }
    }

    /** The dump, the field's text and selection at the end last; the recorder told nothing more. */
    fun stop(): String {
        prefs.unregisterOnSharedPreferenceChangeListener(prefsListener)
        check(!synchronized(lines) { tooLong }) { "too long: over $MAX_LINES lines, nothing kept" }
        wrapped?.first?.let { ic ->
            var end: String? = null
            val read = Runnable {
                runCatching { ic.getExtractedText(ExtractedTextRequest(), 0) }.getOrNull()?.let {
                    end = "text=${BoardDump.quote(it.text?.toString().orEmpty())} sel=${it.selectionStart + it.startOffset},${it.selectionEnd + it.startOffset}"
                }
            }
            // the editor is the main thread's: the shell's call comes on a binder thread, the JVM replay's on main
            if (Looper.myLooper() == Looper.getMainLooper()) {
                read.run()
            } else {
                val done = CountDownLatch(1)
                Handler(Looper.getMainLooper()).post { read.run(); done.countDown() }
                done.await(END_WAIT_MS, TimeUnit.MILLISECONDS)
            }
            end?.let { said(Kind.END, it) }
        }
        return BoardDump.write(BoardDump(display, startPrefs, synchronized(lines) { lines.toList() }, packs))
    }

    private inner class Edits(base: InputConnection) : InputConnectionWrapper(base, false) {
        private fun edit(text: String) = said(Kind.EDIT, text)

        override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean {
            edit("commit ${q(text)} $newCursorPosition")
            return super.commitText(text, newCursorPosition)
        }

        override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean {
            edit("compose ${q(text)} $newCursorPosition")
            return super.setComposingText(text, newCursorPosition)
        }

        override fun setComposingRegion(start: Int, end: Int): Boolean {
            edit("region $start,$end")
            return super.setComposingRegion(start, end)
        }

        override fun finishComposingText(): Boolean {
            edit("finish")
            return super.finishComposingText()
        }

        override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
            edit("delete $beforeLength,$afterLength")
            return super.deleteSurroundingText(beforeLength, afterLength)
        }

        override fun deleteSurroundingTextInCodePoints(beforeLength: Int, afterLength: Int): Boolean {
            edit("deletecp $beforeLength,$afterLength")
            return super.deleteSurroundingTextInCodePoints(beforeLength, afterLength)
        }

        override fun setSelection(start: Int, end: Int): Boolean {
            edit("select $start,$end")
            return super.setSelection(start, end)
        }

        override fun sendKeyEvent(event: KeyEvent): Boolean {
            // the code as a number: its name is Android's (and the JVM's stub knows none)
            edit("key ${if (event.action == KeyEvent.ACTION_DOWN) "down" else "up"} ${event.keyCode} meta=${event.metaState}")
            return super.sendKeyEvent(event)
        }

        override fun performEditorAction(editorAction: Int): Boolean {
            edit("action $editorAction")
            return super.performEditorAction(editorAction)
        }

        override fun performContextMenuAction(id: Int): Boolean {
            edit("menu $id")
            return super.performContextMenuAction(id)
        }
    }

    companion object {
        private const val CONTEXT = 64
        private const val END_WAIT_MS = 2_000L
        private const val CANDIDATES = 5

        // well past the 64 KB a recording may be, so only one left running reaches it
        private const val MAX_LINES = 50_000

        // the process's own, different every run: nothing a replay could set
        private val RUNTIME = setOf("pid")

        private fun q(text: CharSequence?) = BoardDump.quote(text?.toString().orEmpty())

        /**
         * As [BoardDump.act] writes it, every kind named here so a field added or renamed is a choice made here and
         * not a corpus quietly changed; stable across runs: no object's hash (a hold says only that there is one), a
         * glide's path summed up as its size and the CRC-32 of each value × 10 (in Float) as floor(x + 0.5) (Java's
         * Math.round, not Rust's f32::round), in decimal, run together.
         */
        @Suppress("CyclomaticComplexMethod")
        fun text(action: KeyAction): String = when (action) {
            is KeyAction.HostKeyAction -> BoardDump.act(
                "HostKeyAction", "act" to action.act, "code" to action.code, "states" to action.states.toInt(), "touch" to action.touch?.let(::touch),
            )
            is KeyAction.SymAction -> BoardDump.act(
                "SymAction", "sym" to action.sym.sym, "states" to action.states.toInt(), "touch" to action.touch?.let(::touch), "hold" to action.hold?.let { true },
            )
            is KeyAction.BackspaceDownAction -> BoardDump.act("BackspaceDownAction")
            is KeyAction.CommitAction -> BoardDump.act(
                "CommitAction", "text" to action.text, "replacing" to action.replacing, "punctuation" to action.punctuation, "voice" to action.voice,
            )
            is KeyAction.CapsAction -> BoardDump.act("CapsAction", "lock" to action.lock)
            KeyAction.NewlineAction -> BoardDump.act("NewlineAction")
            KeyAction.QuickPhraseAction -> BoardDump.act("QuickPhraseAction")
            KeyAction.UnicodeAction -> BoardDump.act("UnicodeAction")
            KeyAction.LangSwitchAction -> BoardDump.act("LangSwitchAction")
            KeyAction.ShowInputMethodPickerAction -> BoardDump.act("ShowInputMethodPickerAction")
            is KeyAction.SwitchInputMethodAction -> BoardDump.act("SwitchInputMethodAction", "uniqueName" to action.uniqueName)
            is KeyAction.LayoutSwitchAction -> BoardDump.act("LayoutSwitchAction", "act" to action.act)
            is KeyAction.MoveSelectionAction -> if (action.lines.isEmpty()) {
                BoardDump.act("MoveSelectionAction", "start" to action.start, "end" to action.end)
            } else {
                BoardDump.act("MoveSelectionAction", "start" to action.start, "end" to action.end, "lines" to action.lines)
            }
            is KeyAction.DeleteSelectionAction -> BoardDump.act("DeleteSelectionAction", "totalCnt" to action.totalCnt)
            KeyAction.BeginSelectionSwipeAction -> BoardDump.act("BeginSelectionSwipeAction")
            KeyAction.BeginSwipeSelectAction -> BoardDump.act("BeginSwipeSelectAction")
            KeyAction.EndSwipeSelectAction -> BoardDump.act("EndSwipeSelectAction")
            is KeyAction.SwipeSelectAction -> BoardDump.act("SwipeSelectAction", "steps" to action.steps, "lines" to action.lines)
            is KeyAction.EditListAction -> BoardDump.act("EditListAction", "name" to action.name, "layout" to action.layout)
            is KeyAction.PickerSwitchAction -> BoardDump.act("PickerSwitchAction", "key" to action.key)
            is KeyAction.SpaceLongPressAction -> BoardDump.act("SpaceLongPressAction", "pointer" to action.pointer)
            KeyAction.PanelBackAction -> BoardDump.act("PanelBackAction")
            KeyAction.PanelLockAction -> BoardDump.act("PanelLockAction")
            is KeyAction.EmojiSearchAction -> BoardDump.act("EmojiSearchAction", "on" to action.on)
            is KeyAction.GlideAction -> action.glide.let { g ->
                val crc = CRC32()
                g.path.forEach { crc.update(Math.round(it * 10).toString().toByteArray()) }
                BoardDump.act(
                    "GlideAction", "points" to g.path.size, "crc" to crc.value, "keys" to g.layout.keys.joinToString("") { it.first.toString() },
                    "shift" to g.shift, "capsLock" to g.capsLock,
                )
            }
            is KeyAction.ShortcutAction -> when (val c = action.shortcut) {
                is KeyShortcut.Command -> BoardDump.act("ShortcutAction", "command" to c.command)
                is KeyShortcut.Text -> BoardDump.act("ShortcutAction", "text" to c.text, "variables" to c.variables)
                is KeyShortcut.Press -> BoardDump.act("ShortcutAction", "press" to c.c)
                KeyShortcut.None -> BoardDump.act("ShortcutAction")
            }
        }

        private fun touch(t: Touch) = BoardDump.Group(
            "dx" to t.dx, "dy" to t.dy, "widthDp" to t.widthDp, "heightDp" to t.heightDp,
            "near" to t.near.map { BoardDump.Group("char" to it.char, "nx" to it.nx, "ny" to it.ny, "nw" to it.nw, "nh" to it.nh, "stacked" to it.stacked) },
        )

        /** Null for what does not change the field or the keys: the status area, tips, offers. */
        fun text(event: HostEvent): String? = when (event) {
            is HostEvent.Commit -> "commit ${q(event.text)} ${event.cursor}"
            is HostEvent.ClientPreedit -> "preedit ${q(event.text.toString())} ${event.text.cursor}"
            is HostEvent.InputPanel -> "panel ${q(event.preedit.toString())} ${event.preedit.cursor} up=${q(event.auxUp.toString())} down=${q(event.auxDown.toString())}"
            is HostEvent.Candidates -> "candidates ${event.total}${if (event.predicting) " predicting" else ""} " +
                event.candidates.take(CANDIDATES).joinToString(" ") { q(it.text) }
            is HostEvent.Paged -> "paged ${event.cursorIndex} " + event.candidates.take(CANDIDATES).joinToString(" ") { q(it.text) }
            is HostEvent.Key, is HostEvent.DeleteSurrounding -> event.toString()
            is HostEvent.InputMethodChanged -> "im ${q(event.entry.uniqueName)}"
            else -> null
        }
    }
}
