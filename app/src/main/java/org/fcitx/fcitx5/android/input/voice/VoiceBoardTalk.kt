/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.MotionEvent
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import androidx.lifecycle.lifecycleScope
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard.Act
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard.State
import org.fcitx.fcitx5.android.input.BaseInputView
import org.fcitx.fcitx5.android.input.InputView
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.learning.UndoChip

/** 按住说话 on [VoiceBoard]: one key's finger to a [VoiceSession], said on the key, and the keys pressed beside a talk. */
class VoiceBoardTalk(
    private val inputView: InputView,
    private val board: VoiceBoardView,
    private val act: (KeyAction) -> Unit,
    /** The board's own key, in its turn. */
    private val run: (Int) -> Unit,
) : BaseInputView.Hold {
    private val service = inputView.service
    private val rules = RustVoiceBoard()
    private val main = Handler(Looper.getMainLooper())
    private var session: VoiceSession? = null

    // 正在听 once the microphone is really on and the models in
    private var status = VoiceCardStatus<Int>()

    // shown on the key where the field cannot
    private var heard = ""

    /** A finger is talking: the board's other keys and its bar do nothing. */
    val held: Boolean get() = rules.state.let { it == State.PRESSED || it == State.HELD || it == State.CANCEL }

    init {
        board.talk = object : VoiceBoardView.Talk {
            override fun down() = acts(rules.down(now()))
            override fun moved(dyDp: Float) = acts(rules.moved(dyDp, now()))
            override fun up() = acts(rules.up(now()))
            override fun taken() = acts(rules.letGo())
            override fun tapped() = acts(rules.tapped(now()))
        }
    }

    private fun now() = SystemClock.uptimeMillis()

    fun key(key: Int) {
        inputView.unsay()
        acts(rules.key(key))
    }

    private fun acts(acts: List<Act>) {
        for (a in acts) {
            when (a) {
                Act.Talk.START -> start()
                Act.Talk.GOES_ON -> {
                    session?.goesOn()
                    quietFromNow()
                }
                Act.Talk.ZONE_IN, Act.Talk.ZONE_OUT -> {
                    status.zone(cancel = a == Act.Talk.ZONE_IN)
                    VoiceStyle.vibrate(board)
                }
                Act.Talk.FINISH -> session?.finish(now())
                Act.Talk.TYPE_SHOWN -> session?.typeShown(now())
                Act.Talk.STOP_NOW -> session?.stopNow(now())
                Act.Talk.CUT -> session?.cut()
                Act.Talk.DROP -> session?.drop()
                is Act.Key -> run(a.key)
            }
        }
        show()
    }

    private val tick = Runnable {
        acts(rules.tick(now()))
    }

    private val quiet = Runnable { acts(rules.quiet()) }

    private fun quietFromNow() {
        main.removeCallbacks(quiet)
        if (rules.state == State.TAPPED) main.postDelayed(quiet, VoiceTap.QUIET_MS)
    }

    private fun start() {
        inputView.unsay()
        main.removeCallbacks(plain)
        if (inputView.hold != null || !VoiceFeature.packReady(inputView.context, open = false) || !VoiceFeature.permitted(inputView)) {
            rules.ended()
            return
        }
        status = VoiceCardStatus()
        heard = ""
        rules.began("")
        var landed = false
        inputView.hold = this
        VoiceStyle.vibrate(board)
        main.postDelayed(tick, RustVoiceBoard.TAP_MS)
        val made = VoiceSession(service, inputView.fcitx, ui, asItGoes = false) {
            // read as its first words go in: selected at the press, it may no longer be
            if (!landed) rules.began(over())
            landed = true
            act(KeyAction.CommitAction(it, voice = true))
        }
        session = made
        made.begin()
    }

    private fun over(): String =
        if (session?.composes == true) "" else service.currentInputConnection?.getSelectedText(0)?.toString().orEmpty()

    private val ui = object : VoiceSession.Ui {
        override fun ready() = cue(status.micOn())

        override fun loading() {
            status.loading()
            show()
        }

        override fun loaded() = cue(status.loaded())

        override fun silent() {
            status.silent()
            show()
        }

        override fun heard(text: String) {
            this@VoiceBoardTalk.heard = if (session?.inField == true) "" else text
            quietFromNow()
            show()
        }

        override fun level(level: Float) = board.level(level)

        override fun recognizing() {
            main.removeCallbacks(quiet)
            show()
        }

        override fun ended(message: Int?) = this@VoiceBoardTalk.ended(message)

        override fun interrupted() = acts(rules.interrupted())

        override fun notice(message: Int) {
            inputView.say(service.getString(message))
        }
    }

    private fun cue(now: Boolean) {
        if (now) VoiceStyle.vibrate(board, cue = true)
        show()
    }

    private fun ended(message: Int?) {
        main.removeCallbacks(tick)
        main.removeCallbacks(quiet)
        val talk = session
        session = null
        if (inputView.hold === this) inputView.hold = null
        val waiting = rules.ended()
        show()
        when (message) {
            null -> {}
            R.string.voice_hold_nothing -> {
                board.show(VoiceBoardView.Said(service.getString(message)), State.IDLE)
                main.postDelayed(plain, NOTHING_MS)
            }
            else -> inputView.say(service.getString(message))
        }
        // the text goes in by way of the engine's thread and back: the keys and 撤销 come after it, in its field alone
        val field = fieldsLeft
        service.postFcitxJob {
            service.lifecycleScope.launch(Dispatchers.Main) {
                if (field == fieldsLeft && talk?.sameField != false) acts(waiting)
                if (waiting.isEmpty() && message == null) offerUndo()
            }
        }
    }

    private val plain = Runnable { show() }

    private fun show() {
        if (rules.state != State.IDLE) main.removeCallbacks(plain)
        board.show(said(), rules.state)
    }

    private fun said(): VoiceBoardView.Said {
        fun text(id: Int) = service.getString(id)
        val state = rules.state
        val line = when (status.line) {
            VoiceCardStatus.Line.SILENT -> R.string.voice_hold_silent
            VoiceCardStatus.Line.LOADING -> R.string.voice_hold_loading
            VoiceCardStatus.Line.PREPARING -> R.string.voice_hold_preparing
            else -> null
        }
        val tail = heard.takeIf { it.isNotEmpty() }?.let { if (it.length > TAIL) "…" + it.takeLast(TAIL) else it }
        return when (state) {
            State.IDLE -> VoiceBoardView.Said(text(R.string.voice_board_talk))
            State.CANCEL -> VoiceBoardView.Said(text(R.string.voice_board_cancel))
            State.ENDING -> VoiceBoardView.Said(text(R.string.voice_hold_recognizing))
            State.PRESSED, State.HELD ->
                if (line != null) VoiceBoardView.Said(text(line))
                else if (tail != null) VoiceBoardView.Said(tail, text(R.string.voice_board_lift), waves = true)
                else VoiceBoardView.Said(text(R.string.voice_board_lift), text(R.string.voice_board_lift_hint), waves = true)
            State.TAPPED ->
                if (line != null) VoiceBoardView.Said(text(line), text(R.string.voice_board_tap_hint))
                else VoiceBoardView.Said(tail ?: text(R.string.voice_hold_listening), text(R.string.voice_board_tap_hint), waves = true)
        }
    }

    /** What went into the field, a talk's or not. */
    fun wentIn(text: String, voice: Boolean) {
        if (voice) return rules.wrote(text)
        rules.forget()
        inputView.voiceBoard.typedAside()
    }

    private fun before(): String {
        val ic = service.currentInputConnection ?: return ""
        // over a selection the cursor is not where the talk left it
        if (!ic.getSelectedText(0).isNullOrEmpty()) return ""
        return ic.getTextBeforeCursor(rules.units, 0)?.toString().orEmpty()
    }

    /** [slot] in place of the mark the talk just ended with. */
    fun overMark(slot: String): Boolean {
        if (rules.count == null || !rules.mark(slot, before())) return false
        service.putAround(1, 0, slot, slot.length)
        return true
    }

    private fun offerUndo() {
        val count = rules.count ?: return
        if (count == 0 || !inputView.voiceBoard.shown || !AppPrefs.getInstance().internal.voiceBoardUndo.getValue()) return
        if (!service.isInputViewShown) return
        inputView.say(service.getString(R.string.voice_board_typed, count), UndoChip.Undo(::undo, lapsed = { offered = false }))
        offered = true
    }

    private var offered = false
    private var fieldsLeft = 0

    /** What was said is another field's, or the keyboard is put away. */
    fun fieldLeft() {
        fieldsLeft++
        rules.forget()
        if (offered) inputView.unsay()
    }

    private fun undo() {
        offered = false
        val undone = rules.undo(before())
        if (undone == null) {
            inputView.say(service.getString(R.string.nothing_to_restore))
        } else if (undone.put.isEmpty()) {
            service.deleteBefore(undone.delete)
        } else {
            service.putAround(undone.delete, 0, undone.put, undone.put.length)
        }
    }

    override fun touched(ev: MotionEvent) = Unit

    override fun inputEnded(how: BaseInputView.Hold.InputEnd) {
        val session = session ?: return
        if (how == BaseInputView.Hold.InputEnd.STARTED && session.sameField) return
        // where a lift would cancel, nothing is typed; the keys that waited were for this field
        val drops = rules.left().isNotEmpty()
        when {
            drops -> session.drop()
            how == BaseInputView.Hold.InputEnd.HIDDEN -> session.hidden(now())
            else -> {
                session.remade = how == BaseInputView.Hold.InputEnd.REMADE
                session.typeNow()
            }
        }
    }

    private companion object {
        const val NOTHING_MS = 1000L
        const val TAIL = 8
    }
}
