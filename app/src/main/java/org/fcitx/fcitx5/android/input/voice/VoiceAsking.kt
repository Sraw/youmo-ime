/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.voice

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustEditing
import org.fcitx.fcitx5.android.engine.rs.RustVoiceAsk
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.input.learning.UndoChip

/** What the engine asks is shown above the keyboard where the field may be read ([sensitive] not, input [started]). */
class VoiceAsking(
    private val service: FcitxInputMethodService,
    private val voiceAsk: RustVoiceAsk,
    private val session: RustEditing,
    private val sensitive: () -> Boolean,
    private val started: () -> Boolean,
) {

    /** Whether the engine is given voice's text here, its talks' stretches too. */
    val asks: Boolean get() = RustVoiceAsk.asks(remembers, sensitive())

    private val remembers get() = AppPrefs.getInstance().internal.voiceAskRemember.getValue()

    private fun now() = RustVoiceAsk.Now(remembers, sensitive(), started())

    // read before the cursor now that it is in; elsewhere the engine is not given voice's text at all
    fun tell(text: String) {
        val prefs = AppPrefs.getInstance().internal
        if (!voiceAsk.told(now())) {
            service.postFcitxJob { voiceEditsEnd() }
            return
        }
        val before = service.currentInputConnection?.getTextBeforeCursor(FcitxInputMethodService.ContextChars, 0)?.toString()
        // the engine not looking for it again
        val hinted = prefs.voiceAskHintShown.getValue()
        service.postFcitxJob { voiceSaid(text, before, hinted) }
    }

    // typed while a talk goes on, the following ended: the talk's text told once it is over
    fun put(text: String) {
        when (voiceAsk.putIn(text)) {
            RustVoiceAsk.Put.REPORT -> reportVoicePut(text)
            RustVoiceAsk.Put.END -> service.postFcitxJob { voiceEditsEnd() }
            RustVoiceAsk.Put.NONE -> Unit
        }
    }

    // shown once the field reads as the engine has it. The field read only while still the one [text] went in
    // (onFinishInput resets the window) and not a password's; its code in it not read as text
    private fun reportVoicePut(text: String) {
        val window = voiceAsk.window
        service.postFcitxJob {
            val reply = voicePutIn(text)
            val ask = reply.ask
            // nothing for the main thread
            if (reply.open && ask == null) return@postFcitxJob
            val read = withContext(Dispatchers.Main) {
                val ic = service.currentInputConnection
                if (!voiceAsk.replied(window, reply.open, ask != null, now()) || ic == null) null
                else session.beforeCode(ic.getTextBeforeCursor(FcitxInputMethodService.ContextChars, 0))?.toString() to
                    session.afterCode(ic.getTextAfterCursor(FcitxInputMethodService.ContextChars, 0))?.toString()
            } ?: return@postFcitxJob
            val confirmed = voiceConfirm(read.first, read.second) ?: return@postFcitxJob
            withContext(Dispatchers.Main) { askVoiceWord(window, confirmed) }
        }
    }

    private fun askVoiceWord(window: Int, ask: VoiceEdits.Ask) {
        val prefs = AppPrefs.getInstance().internal
        val said = voiceAsk.says(window, ask.hint, ask.always, prefs.voiceAskHintShown.getValue(), now()) ?: return
        if (said == RustVoiceAsk.Said.HINT) {
            prefs.voiceAskHintShown.setValue(true)
            service.say(service.getString(R.string.voice_ask_hint), ms = EngineNotices.ONCE_MS)
            return
        }
        prefs.voiceAskShown.setValue(prefs.voiceAskShown.getValue() + 1)
        val (text, action) =
            if (said == RustVoiceAsk.Said.ALWAYS) service.getString(R.string.voice_ask_always, ask.heard, ask.word) to R.string.voice_ask_always_action
            else service.getString(R.string.voice_ask_remember, ask.word) to R.string.voice_ask_remember_action
        service.say(text, UndoChip.Undo({ rememberVoiceWord(ask) }, action = action))
    }

    // the word added drops the engine's sessions: the bar's 联想 of the old one reset away, not left to tap
    private fun rememberVoiceWord(ask: VoiceEdits.Ask) {
        service.postFcitxJob {
            val added = voiceRemember(ask)
            // a commit, not a drop: text written meanwhile is the user's to keep
            if (added) reset()
            withContext(Dispatchers.Main) {
                val said = voiceAsk.after(added, ask.always)
                if (said == RustVoiceAsk.Said.FAILED) return@withContext service.say(R.string.voice_ask_failed)
                val taken = AppPrefs.getInstance().internal.voiceAskTaken
                taken.setValue(taken.getValue() + 1)
                service.say(service.getString(if (said == RustVoiceAsk.Said.ALWAYS_DONE) R.string.voice_ask_always_done else R.string.voice_ask_remembered, ask.word), UndoChip.Undo({
                    taken.setValue(maxOf(0, taken.getValue() - 1))
                    service.postFcitxJob { voiceForget(ask) }
                }))
            }
        }
    }
}
