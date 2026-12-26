/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.view.MotionEvent
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.ScancodeMapping
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.rs.RustBackspaceHold
import org.fcitx.fcitx5.android.engine.rs.RustBoardTouch
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut

sealed class KeyAction {

    /**
     * [touch]: where a typing key's tap fell and the keys around it, the engine's to read. [whileTyping]: nothing once what
     * is typed is gone (分词 lifted after another finger's space).
     */
    data class HostKeyAction(
        val act: String,
        val code: Int = ScancodeMapping.charToScancode(act[0]),
        val states: KeyStates = KeyStates.Virtual,
        val touch: Touch? = null,
        val whileTyping: Boolean = false,
    ) : KeyAction() {
        // as before touches: a key's wiring (TextSceneWiringTest's snapshots) declares none
        override fun toString() = "HostKeyAction(act=$act, code=$code, states=$states${touch?.let { ", touch=$it" }.orEmpty()})"
    }

    /** [hold]: a held ⌫'s repeat's, which stops it ([RustBackspaceHold]). */
    data class SymAction(
        val sym: KeySym,
        val states: KeyStates = KeyStates.Virtual,
        val touch: Touch? = null,
        val hold: RustBackspaceHold? = null,
    ) : KeyAction() {
        override fun toString() = "SymAction(sym=$sym, states=$states${touch?.let { ", touch=$it" }.orEmpty()})"

        companion object {
            /** One of 横竖撇点折 as StrokeKeys.STROKES has them. */
            fun stroke(stroke: Char) = SymAction(KeySym(UNICODE + Keyboard.strokeKey(stroke)), KeyStates.Virtual)

            /** 1–4, as 展开候选's tone keys send it. */
            fun tone(tone: Int) = SymAction(KeySym(UNICODE + Keyboard.FILTER_TONES.first + tone - 1), KeyStates.Virtual)

            /** 全/单 the other way, for the page's key and the command: as the engine answered last. */
            fun singlesKey() = if (EngineState.filter.value.singles) Keyboard.FILTER_SINGLES_OFF else Keyboard.FILTER_SINGLES_ON

            /** A line drawn on the keys as 筛选方式 reads it; none where it is no stroke or tone. */
            fun drawn(path: FloatArray, tones: Boolean) =
                if (tones) RustBoardTouch.toneOf(path)?.let(::tone) else RustBoardTouch.strokeOf(path)?.let(::stroke)
        }
    }

    /** What is typed as it does, told [hold] in its turn on the host's thread. */
    class BackspaceDownAction(val hold: RustBackspaceHold) : KeyAction()

    /**
     * In place of [replacing] if that is what is before the cursor. [punctuation]: held back as the punctuation
     * keys are while the mapping is not known. [voice]: a talk's text (语音先问再记 follows it). [marks]: the nine keys' 1's,
     * the punctuation the bar offers the rest of its list with (`RustMarkOffers`).
     */
    data class CommitAction(
        val text: String, val replacing: String = "", val punctuation: Boolean = false, val voice: Boolean = false, val marks: Map<String, String>? = null,
    ) : KeyAction()

    data class CapsAction(val lock: Boolean) : KeyAction()

    /** Long-press Return's 换行 (`newline`). */
    data object NewlineAction : KeyAction()

    data object QuickPhraseAction : KeyAction()

    data object UnicodeAction : KeyAction()

    data object LangSwitchAction : KeyAction()

    data object ShowInputMethodPickerAction : KeyAction()

    /** 选输入法's pick, as 🌐's: [uniqueName] becomes the default, not the picker's for this field only. */
    data class SwitchInputMethodAction(val uniqueName: String) : KeyAction()

    data class LayoutSwitchAction(val act: String = "") : KeyAction()

    /** Backspace's swipe: [start] characters right (left negative), then [lines]. */
    data class MoveSelectionAction(val start: Int = 0, val end: Int = 0, val lines: List<SpaceCursor.Line> = emptyList()) : KeyAction()

    data class DeleteSelectionAction(val totalCnt: Int = 0) : KeyAction()

    /** Precedes its [MoveSelectionAction]s. */
    data object BeginSelectionSwipeAction : KeyAction()

    /** The selection starts at the cursor; precedes its [SwipeSelectAction]s. */
    data object BeginSwipeSelectAction : KeyAction()

    /** The selection stays, the editor's as it reported it. */
    data object EndSwipeSelectAction : KeyAction()

    /** Then [lines] up or down, as the space's slide moves the cursor. */
    class SwipeSelectAction(val steps: Int, val lines: List<SpaceCursor.Line> = emptyList()) : KeyAction()

    /** The pencil over the long press of the key [name]: its editor in the app; [layout], the user's layout it is on. */
    data class EditListAction(val name: String, val layout: String?) : KeyAction()

    data class PickerSwitchAction(val key: PickerWindow.Key? = null) : KeyAction()

    /** [pointer]: the finger holding the key, which hold to talk follows */
    data class SpaceLongPressAction(val pointer: Int = MotionEvent.INVALID_POINTER_ID) : KeyAction()

    data object PanelBackAction : KeyAction()

    /** It stays after a symbol is picked, for a run of them. */
    data object PanelLockAction : KeyAction()

    data class EmojiSearchAction(val on: Boolean) : KeyAction()

    class GlideAction(val glide: Glide) : KeyAction()

    /** Never None; run once what is typed is put in (KeyShortcutRunner). */
    data class ShortcutAction(val shortcut: KeyShortcut) : KeyAction()
}
