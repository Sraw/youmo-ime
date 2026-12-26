/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.RustEngineSetup
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.ffi.RsEndMark
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHint
import org.fcitx.fcitx5.android.engine.rs.ffi.RsMessage
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPolishFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRunConfig
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSensitivity
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTaken
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceField
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.RustEditing
import org.fcitx.fcitx5.android.engine.rs.RustVoiceRun
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.input.editing.toEditorTraits
import org.fcitx.fcitx5.android.utils.audioManager
import timber.log.Timber
import java.util.EnumSet
import java.util.concurrent.Executor

/**
 * One talk, however started (space held, [VoiceHoldSession]; bar microphone tapped, [VoiceTapOverlay]): what the
 * user does and what the field does are told to `youmo-voice`'s talk ([VoiceListener] runs it), what it answers is
 * done here: what is heard composes in the field, what was said is [commit]ted once it [finish]es (or, tapped to
 * end, at once as it shows: [typeShown]), into the field it was said for and never a password. Used from the main thread.
 *
 * Others may take what composes: the app sending or clearing it (not typed again), or the cursor
 * moved or input restarted (taken away; composes anew where the cursor is).
 */
class VoiceSession(
    private val service: FcitxInputMethodService,
    private val fcitx: HostConnection,
    private val ui: Ui,
    private val asItGoes: Boolean,
    private val commit: (String) -> Unit,
) {
    interface Ui {
        /** its first sample not zero: 正在听 and a short vibration once the models are in too ([VoiceCardStatus]), 准备中 before */
        fun ready()

        /** The models have to be read in first: 加载中 till [loaded], never 正在听 before, though the sound is kept from the press. */
        fun loading()

        fun loaded()

        /** 2 s of zeroes: 麦克风没有声音 until [ready] */
        fun silent()

        fun heard(text: String)

        fun level(level: Float)

        fun recognizing()

        /** [message] null: typed or dropped; else shown a moment. */
        fun ended(@StringRes message: Int?)

        /** Another app took the sound (a call ringing, an alarm): [stopNow], or [drop] where a lift would drop it. */
        fun interrupted()

        /** The status line says [message] while the talk goes on (the enhanced voice hot or behind). */
        fun notice(@StringRes message: Int)
    }

    // the same one after input restarts in it (another EditorInfo, the same app and view id)
    private val field = service.currentInputEditorInfo
    private val main = Handler(Looper.getMainLooper())
    private var listener: VoiceListener? = null

    /** Not in a password, nor over a word the field composes already (English's); there only the session's view shows it. */
    val composes = service.voiceComposes

    // ours: taken away if nothing is typed
    private var composing = false

    // nothing composes, what is left goes straight into the field
    private var direct = false

    var over = false
        private set

    var stopped = false
        private set

    val sameField get() = service.sameField(field)

    // never offered to the field after it
    private val sensitive = service.inSensitiveField

    /** What is heard shows in the field now, not on the session's view alone. */
    val inField get() = composes && service.voiceOwnsComposing

    // the field as the talk last heard of it
    private var fieldTold: RsVoiceEvent.FieldInfo? = null

    // a tap's uptime ms, for the device check's number once its text is in
    private var tappedAt = 0L
    private var typedOnTap = false

    private val timed get() = BuildConfig.DEBUG || CoreLog.verbose

    /** The models load meanwhile. */
    fun begin() {
        service.watchVoice(::taken)
        service.voiceTalkBegan()
        val prefs = AppPrefs.getInstance()
        val audio = service.audioManager.takeIf { prefs.keyboard.voicePausePlayback.getValue() }
        val language = VoiceRunLanguage(VoiceEngine.language(fcitx) { service.voiceKeepsStretches })
        // read once: the platform's detector and the run's cuts at the same threshold
        val sensitivity = prefs.keyboard.voiceSensitivity.getValue().rs
        val made = try {
            val threshold = RustVoiceRun.vadThreshold(sensitivity)
            val models = VoiceSession.models?.invoke(language, audio, threshold) ?: DeviceVoiceModels(
                fcitx, language,
                habits = prefs.internal.useHabits.getValue(),
                // a setting, not a habit: written so with 不用我的输入习惯 too
                units = prefs.keyboard.voiceUnitSymbols.getValue(),
                audio = audio,
                threshold = threshold,
            )
            models to RustVoiceRun(config(models.enhanced, sensitivity), language, jni = RustEngineSetup.jni)
        } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
            // the Rust library not loading: said on the card, not a crash of the keyboard
            Timber.w(e, "voice run")
            end(R.string.voice_recognition_failed)
            return
        }
        val (models, run) = made
        val out = object : VoiceListener.Out {
            override fun apply(op: RsVoiceOp) = this@VoiceSession.apply(op)

            override fun interrupted() {
                if (!over) ui.interrupted()
            }
        }
        val listener = VoiceListener(run, models, out, timed, thread ?: VoiceListener.executor)
        this.listener = listener
        language.listener = listener
        tellField(force = true)
        listener.start(SystemClock.uptimeMillis())
        main.postDelayed(tick, TICK_MS)
    }

    private fun config(enhanced: Boolean, sensitivity: RsSensitivity): RsRunConfig {
        val prefs = AppPrefs.getInstance().keyboard
        val traits = field?.toEditorTraits(service.packageName)
        return RsRunConfig(
            // typing as it is said needs the field's composing text: not over fcitx's
            asItGoes = asItGoes && composes,
            composes = composes,
            endMark = when (prefs.voiceEndMark.getValue().mode) {
                VoiceEnd.Mode.AUTO -> RsEndMark.AUTO
                VoiceEnd.Mode.KEEP -> RsEndMark.KEEP
                VoiceEnd.Mode.DROP -> RsEndMark.DROP
            },
            field = traits?.let {
                RsVoiceField(it.isSearch, it.isUri, it.isEmail, it.sends, it.isShortMessage, it.isMultiLine, field.packageName)
            },
            polishHinted = polishHinted.map { if (it == PolishFailure.LOAD) RsPolishFailure.LOAD else RsPolishFailure.RUN },
            enhanced = enhanced,
            sensitivity = sensitivity,
            marksAsSpaces = prefs.voiceMarksAsSpaces.getValue(),
        )
    }


    // the run's clock: the tail's end and the give-ups are its, read at each tick
    private val tick = object : Runnable {
        override fun run() {
            if (over) return
            // nothing of the talk goes in here, and a hidden keyboard or one not up yet is not told of the field
            if (!sameField) return typeNow()
            tellField()
            tell(RsVoiceEvent.Tick(SystemClock.uptimeMillis()))
            main.postDelayed(this, TICK_MS)
        }
    }

    private fun tell(event: RsVoiceEvent) {
        listener?.push(event) ?: return
        told?.invoke(event)
    }

    private fun fieldInfo() = RsVoiceEvent.FieldInfo(sameField, service.inPasswordField, !direct && service.voiceOwnsComposing)

    // the engine composing now (another finger typing), a password: what the talk types follows it. Not another field:
    // told of it, the run would have no text left to offer; [typeNow] is next
    private fun tellField(force: Boolean = false) {
        if (!force && !sameField) return
        val info = fieldInfo()
        if (!force && info == fieldTold) return
        fieldTold = info
        tell(info)
    }

    // the app took it (sent, cleared): what is said next is a new utterance, nothing joined or typed again;
    // left as text, counted as typed. Else taken away, composed anew on the next heard
    private fun taken(how: RustEditing.Taken) {
        if (over) return
        composing = false
        if (how != RustEditing.Taken.AWAY) lastTaken = VoiceTaken(service.voiceComposed, sensitive, how)
        tellField()
        listener?.taken(
            when (how) {
                RustEditing.Taken.AWAY -> RsTaken.AWAY
                RustEditing.Taken.LEFT -> RsTaken.LEFT
                RustEditing.Taken.GONE -> RsTaken.GONE
            }
        )
    }

    private var lastTaken: VoiceTaken? = null

    // what of the talk's last text the app has not taken, had it been answered before that
    private fun textOf(op: RsVoiceOp.Commit, inField: Boolean): String? {
        val taken = lastTaken?.takeIf { listener?.overtaken == true } ?: return op.text
        return taken.rest(op.text, inField)
    }

    /** [at]: uptime ms of the lift or tap; the tail counts from there. */
    fun finish(at: Long) {
        if (over || stopped) return
        stopped = true
        // at the lift, not after the run's Hint behind the decoding queued on its thread
        ui.recognizing()
        tellField()
        tell(RsVoiceEvent.UserStop(at))
    }

    /** Begun held, found a tap: typed as it is said from here. */
    fun goesOn() {
        if (!over && !stopped && composes) tell(RsVoiceEvent.GoesOn)
    }

    /**
     * Tapped to end: what shows is typed now, nothing more recorded or recognized, and what the talk still had on its way
     * dropped; but what was said while the models loaded, or on a hot phone, and shows nowhere yet is recognized first, as
     * after a lift. [at]: uptime ms of the tap.
     */
    fun typeShown(at: Long) {
        if (over || stopped) return
        stopped = true
        tappedAt = at
        tellField()
        tell(RsVoiceEvent.UserTypeShown(at))
    }

    /** Typed straight into the field once recognized, not through fcitx, which the hidden keyboard focused out. */
    fun hidden(at: Long) {
        if (over) return
        direct = true
        if (composing) service.composeVoice("")
        composing = false
        tellField()
        finish(at)
    }

    /** What comes next is the ringtone or the call, not speech: no tail, what was said still typed. */
    fun stopNow(at: Long) {
        if (over) return
        finish(at)
        tell(RsVoiceEvent.Interrupted(at))
    }

    /** A press after the stop: the tail ends now, what was said is still typed. */
    fun cut() {
        if (!over && stopped) tell(RsVoiceEvent.Interrupted(SystemClock.uptimeMillis()))
    }

    /** Another field, the keyboard gone, the touch taken away. */
    fun drop() {
        if (over) return
        tell(RsVoiceEvent.UserCancel)
        end(null)
    }

    /** [typeNow] for the keyboard made anew (theme, rotation), not for the field left. */
    var remade = false

    // [typeNow] had no text to type
    private var leftWithNothing = false

    // [leftFor] found the run busy: what it answers yet is offered
    private var offersLate = false

    /** The field is being left and its connection is about to go, so not through fcitx's thread. */
    fun typeNow() {
        if (over) return
        val field = fieldInfo()
        if (!field.sameField || field.password) return leftFor(field)
        // what composed is the field's text now, typed in its place
        val ops = listener?.leave(field)?.ops
        leftWithNothing = ops?.none { it is RsVoiceOp.Commit && it.text.isNotBlank() } == true
        ops?.forEach { op ->
            if (op is RsVoiceOp.Commit) {
                val text = textOf(op, inField = true)
                // composing, it stays in the field as text should the connection be closed already
                if (text == null) offerRest(op) else if (composing || remade) service.commitVoice(text) else service.commitVoiceLeaving(text)
                composing = false
            } else {
                apply(op)
            }
        }
        end(null)
    }

    // the field is another by now: nothing of the talk goes in, what is not in its own is offered above the keyboard
    private fun leftFor(field: RsVoiceEvent.FieldInfo, refused: RsVoiceOp? = null) {
        val leave = listener?.leave(field)
        val untyped = StringBuilder()
        var stop: RsVoiceOp? = null
        for (op in listOfNotNull(refused) + leave?.ops.orEmpty()) {
            when (op) {
                is RsVoiceOp.Commit -> untyped.append(textOf(op, inField = false).orEmpty())
                is RsVoiceOp.Compose -> untyped.append(op.typed)
                is RsVoiceOp.Stop -> stop = op
                else -> apply(op)
            }
        }
        leave?.untyped?.let(untyped::append)
        composing = false
        // a password takes down what waits to be offered: nothing of before it comes after
        offersLate = leave?.late == true && !service.inSensitiveField
        if (untyped.isBlank()) stop?.let(::apply) else service.leftUnwritten(untyped.toString(), sensitive)
        end(null)
    }

    // answered as the talk was over: the run was busy as the field went
    private fun applyLate(op: RsVoiceOp) {
        val text = when (op) {
            is RsVoiceOp.Commit -> textOf(op, inField = false).orEmpty()
            is RsVoiceOp.Compose -> op.typed
            else -> ""
        }
        if (offersLate && text.isNotBlank()) {
            offeredLate = true
            return service.leftUnwritten(text, sensitive)
        }
        val lost = op is RsVoiceOp.Commit && text.isNotBlank() && leftWithNothing
        if (lost || (op as? RsVoiceOp.Stop)?.message == RsMessage.FieldLeft && !offeredLate) {
            leftWithNothing = false
            message(RsMessage.FieldLeft)
        }
    }

    private var offeredLate = false

    private fun apply(op: RsVoiceOp) {
        if (over) return applyLate(op)
        // another box of the same view starts with nothing told of it, the run answering for the one before till [tick]
        if (op is RsVoiceOp.Compose || op is RsVoiceOp.Commit) {
            val field = fieldInfo()
            if (!field.sameField || field.password) return leftFor(field, refused = op)
        }
        when (op) {
            is RsVoiceOp.Show -> ui.heard(op.text)
            is RsVoiceOp.Compose -> compose(op.typed, op.composing)
            is RsVoiceOp.Commit -> {
                val text = textOf(op, inField = true)
                if (text == null) offerRest(op) else if (put(text) && tappedAt > 0) typedOnTap = true
            }
            is RsVoiceOp.Level -> ui.level(op.level)
            is RsVoiceOp.Hint -> hint(op.hint)
            is RsVoiceOp.Stop -> {
                if (tappedAt > 0 && timed) {
                    // the device check's number: the tap to the text in and the layer closing
                    Timber.d("voice timing: tapToTypedMs=%d typed=%d", SystemClock.uptimeMillis() - tappedAt, if (typedOnTap) 1 else 0)
                }
                end(message(op.message))
            }
            else -> Unit
        }
    }

    private fun offerRest(op: RsVoiceOp.Commit) = textOf(op, inField = false)?.let { service.leftUnwritten(it, sensitive) }

    // in place of what composed: then the tail composes after it
    private fun compose(typed: String, composing: String) {
        if (direct) {
            // answered before the keyboard hid: counted as typed
            if (typed.isNotEmpty()) service.commitVoice(typed)
            return
        }
        if (typed.isEmpty() && composing.isEmpty()) {
            if (this.composing && sameField) service.composeVoice("")
            this.composing = false
            return
        }
        // not over text selected since the talk was told of the field
        this.composing = service.voiceHeard(typed, composing)
    }

    // stopped already (识别中… showing): the hints before it say nothing more
    private fun hint(hint: RsHint) {
        when (hint) {
            RsHint.LOADING -> if (!stopped) ui.loading()
            RsHint.LOADED -> if (!stopped) ui.loaded()
            RsHint.READY -> if (!stopped) ui.ready()
            RsHint.SILENT -> if (!stopped) ui.silent()
            RsHint.RECOGNIZING -> ui.recognizing()
            RsHint.HOT -> ui.notice(R.string.voice_fun_hot)
            RsHint.BEHIND -> ui.notice(R.string.voice_fun_behind)
            RsHint.STOPPED -> {
                // as another app taking the sound: the microphone stops, what was said is still recognized and typed
                ui.interrupted()
                if (!over) ui.notice(R.string.voice_fun_stopped)
            }
        }
    }

    // through fcitx (the bar's suggestions after it), or with the keyboard hidden straight in. False if
    // it could not go in
    private fun put(text: String): Boolean {
        composing = false
        if (!direct) {
            commit(text)
        } else if (service.currentInputConnection != null) {
            service.commitVoice(text)
        } else {
            return false
        }
        return true
    }

    @StringRes
    private fun message(message: RsMessage?): Int? = when (message) {
        null -> null
        RsMessage.Nothing -> R.string.voice_hold_nothing
        RsMessage.CutShort -> R.string.voice_tap_cut_short
        // said once per cause while the process lives; a hint on a hidden card would go unseen: kept for one that shows
        is RsMessage.PolishFailed -> {
            val why = if (message.why == RsPolishFailure.LOAD) PolishFailure.LOAD else PolishFailure.RUN
            if (!direct && polishHinted.add(why)) R.string.voice_polish_failed else null
        }
        RsMessage.NoModel -> R.string.voice_no_model
        RsMessage.NoMicrophone -> R.string.voice_no_microphone
        RsMessage.RecognitionFailed -> R.string.voice_recognition_failed
        RsMessage.FunUnavailable -> R.string.voice_fun_unavailable
        // the card goes with the field: said above the next one's keyboard. Going home the keyboard still shows a moment
        // after the field left, and would take the word down with it.
        RsMessage.FieldLeft -> {
            val said = if (remade) R.string.voice_not_typed else R.string.voice_field_left
            Handler(Looper.getMainLooper()).postDelayed({ EngineNotices.toldUntilSeen(said, ms = LEFT_MS, keptMs = LEFT_KEPT_MS) }, LEFT_AFTER_MS)
            null
        }
    }

    private fun end(@StringRes message: Int?) {
        if (over) return
        over = true
        main.removeCallbacksAndMessages(null)
        service.watchVoice(null)
        // followed for 语音先问再记
        service.voiceTalkEnded()
        // what composed goes, in the field it composed in only
        if (composing && sameField) service.composeVoice("")
        composing = false
        ui.ended(message)
    }

    /** LOAD: its model not read in; RUN: failing on this talk. */
    enum class PolishFailure { LOAD, RUN }

    companion object {
        /**
         * The JVM tests' microphone and models, given the talk's language and the focus's AudioManager (null with
         * 说话时暂停播放 off): the talk's decisions after them are the app's own, in Rust.
         */
        @VisibleForTesting
        internal var models: ((VoiceRunLanguage, AudioManager?, Float) -> VoiceModels)? = null

        /** The JVM tests' microphone is told what the user and the field did, after the talk. */
        @VisibleForTesting
        internal var told: ((RsVoiceEvent) -> Unit)? = null

        /** The JVM tests' thread for the talk's pushes; null: [VoiceListener.executor]. */
        @VisibleForTesting
        internal var thread: Executor? = null

        // main thread
        @VisibleForTesting
        internal val polishHinted: MutableSet<PolishFailure> = EnumSet.noneOf(PolishFailure::class.java)

        private const val TICK_MS = 50L

        const val MESSAGE_MS = 1200L

        private const val LEFT_MS = 3000L
        private const val LEFT_AFTER_MS = 400L
        private const val LEFT_KEPT_MS = 5 * 60_000L
    }
}
