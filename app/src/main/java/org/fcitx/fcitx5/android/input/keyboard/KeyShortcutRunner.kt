/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.view.KeyEvent
import androidx.core.content.ContextCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.engine.rs.RustShortcutCommands
import org.fcitx.fcitx5.android.host.Retyping
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPage
import org.fcitx.fcitx5.android.input.clipboard.ClipboardWindow
import org.fcitx.fcitx5.android.input.editing.InputConnectionEditor
import org.fcitx.fcitx5.android.input.editing.InputEditor
import org.fcitx.fcitx5.android.input.editing.TextEditingWindow
import org.fcitx.fcitx5.android.input.editing.copyIsSaid
import org.fcitx.fcitx5.android.input.editing.fieldEdgeCtrl
import org.fcitx.fcitx5.android.input.editing.toEditorTraits
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutCommands.Said
import org.fcitx.fcitx5.android.input.learning.UndoChip
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.shortcut.EditPlan
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.wm.InputWindowManager

/** On the main thread; the decisions are [RustShortcutCommands]', this runs them on the service. */
class KeyShortcutRunner(
    private val service: FcitxInputMethodService,
    private val windowManager: InputWindowManager,
    /** A bar button's tap, which the command of its name is. */
    private val press: (ToolbarButton) -> Unit,
    private val chooseKeyboard: () -> Unit,
    /** 🌐's tap. */
    private val switchInputMethod: () -> Unit,
    /** 🌐's long press. */
    private val chooseInputMethod: () -> Unit,
    private val voice: () -> Unit,
    /** 符's tap. */
    private val symbols: () -> Unit,
    private val numberPad: () -> Unit,
    private val candidateReading: () -> Unit,
    /** The menu key's tap, there or taken off. */
    private val toolbar: () -> Unit,
    /** ⋯'s tap, the panel open or not. */
    private val panel: () -> Unit,
    /** No clear is put back over it. */
    private val typing: () -> Boolean,
) {
    private val commands = RustShortcutCommands(service.clearedText, KeyClock::calendar, object : KeyShortcutCommands.Port {
        override val field get() = service.startedField
        override val selection get() = service.currentInputSelection
        override val editor = CuttingEditor(InputConnectionEditor { service.currentInputConnection }, service::textCutPastSession)
        override val connected get() = service.currentInputConnection != null
        override fun textBefore(limit: Int) = service.currentInputConnection?.getTextBeforeCursor(limit, 0)?.toString()
        override fun textAfter(limit: Int) = service.currentInputConnection?.getTextAfterCursor(limit, 0)?.toString()
        override fun selectedText() = service.currentInputConnection?.getSelectedText(0)?.toString()
        override val rawKeys get() = service.currentInputEditorInfo?.toEditorTraits()?.isRawKeyInput == true
        override val sensitive get() = service.inSensitiveField
        override val copySaid get() = copyIsSaid(service.currentInputEditorInfo)
        override val typing get() = this@KeyShortcutRunner.typing()

        override fun say(said: Said, undo: (() -> Unit)?) {
            service.say(service.getString(said.text), undo?.let { UndoChip.Undo(it) })
        }

        // a bracket or a whole pair goes in as the symbol panel's does
        override fun commit(text: String) {
            service.commitOverEngine(text, typed = true)
        }

        override fun quiet(on: Boolean) = service.quiet(on)
        override fun changedPastSession() = service.changedPastSession()

        override fun menu(action: EditPlan.Menu) {
            service.performContextMenuAction(
                when (action) {
                    EditPlan.Menu.SelectAll -> android.R.id.selectAll
                    EditPlan.Menu.Copy -> android.R.id.copy
                    EditPlan.Menu.Cut -> android.R.id.cut
                },
            )
        }

        override fun fieldEdge(start: Boolean, shift: Boolean) = service.sendCombinationKeyEvents(
            if (start) KeyEvent.KEYCODE_MOVE_HOME else KeyEvent.KEYCODE_MOVE_END,
            ctrl = fieldEdgeCtrl(rawKeys),
            shift = shift,
        )

        override fun retype(typed: Retyping, failed: () -> Unit) {
            val keyboard = keyboardOf(typed.im)
            service.postFcitxJob {
                if (!retype(typed, keyboard)) ContextCompat.getMainExecutor(service).execute(failed)
            }
        }

        override fun pass(command: KeyCommand) = passOn(command)
    })

    private val Said.text
        get() = when (this) {
            Said.NothingToCopy -> R.string.nothing_to_copy
            Said.TextCopied -> R.string.text_copied
            Said.NothingToCut -> R.string.nothing_to_cut
            Said.FieldCleared -> R.string.field_cleared
            Said.NothingToRestore -> R.string.nothing_to_restore
            Said.CannotSelectHere -> R.string.cannot_select_here
        }

    fun run(shortcut: KeyShortcut) = commands.run(shortcut)

    /** The field's text, put back by 撤销 or 恢复. */
    fun clear(typing: Retyping?, field: Any? = service.startedField) = commands.clear(typing, field)

    fun restore() = commands.restore()

    private fun passOn(command: KeyCommand) {
        BUTTONS[command]?.let { return press(it) }
        own[command]?.let { return it() }
        when (command) {
            KeyCommand.Paste -> service.paste()
            KeyCommand.Undo -> service.undo(redo = false)
            KeyCommand.Redo -> service.undo(redo = true)
            // the menu opens as the swipe passes its threshold; a lift that got here without it, the panel
            KeyCommand.EditMenu -> windowManager.attachWindow(TextEditingWindow())
            KeyCommand.Clipboard -> windowManager.attachWindow(ClipboardWindow())
            // what is typed put in first, as 符's long press does: else its pinyin is the keyword's start, and the full
            // keyboard's Shift still 分词 over it
            KeyCommand.QuickInput -> {
                val address = service.inAddressField
                service.postFcitxJob {
                    with(service) { commitAndReset(address) }
                    triggerQuickPhrase()
                }
            }
            KeyCommand.Emoji -> windowManager.attachWindow(PickerWindow.Key.Emoji)
            KeyCommand.Voice -> voice()
            KeyCommand.Symbols -> symbols()
            KeyCommand.NumberPad -> numberPad()
            KeyCommand.CandidateReading -> candidateReading()
            KeyCommand.ChooseKeyboard -> chooseKeyboard()
            KeyCommand.SwitchInputMethod -> switchInputMethod()
            // its menu opens as the swipe passes its threshold; a lift that got here without it, 🌐's picker
            KeyCommand.ChooseInputMethod -> chooseInputMethod()
            KeyCommand.HideKeyboard -> service.requestHideSelf(0)
            // BUTTONS' and own's
            KeyCommand.TradSimp, KeyCommand.FullWidth, KeyCommand.Punctuation, KeyCommand.Handwriting, KeyCommand.Floating,
            KeyCommand.FilterKind, KeyCommand.Toolbar, KeyCommand.Panel,
            KeyCommand.CursorLeft, KeyCommand.CursorRight, KeyCommand.CursorUp, KeyCommand.CursorDown,
            KeyCommand.OneHanded, KeyCommand.KeySound, KeyCommand.KeyVibration, KeyCommand.VoiceBoard,
            KeyCommand.Kaomoji, KeyCommand.ClipboardFavorites, KeyCommand.NewLine,
            // CommonKeyActionListener's, on the engine's thread
            KeyCommand.Chaizi, KeyCommand.RepeatCommit, KeyCommand.Candidate2, KeyCommand.Candidate3, KeyCommand.DeleteWord,
            KeyCommand.SwitchLanguage, KeyCommand.ImPinyin, KeyCommand.ImShuangpin, KeyCommand.ImWubi, KeyCommand.ImCangjie,
            KeyCommand.ImZiranma, KeyCommand.ImErbi, KeyCommand.ImWubiPinyin, KeyCommand.ImStroke, KeyCommand.ImEnglish,
            // the field's commands are KeyShortcutCommands' own, never passed on
            KeyCommand.SelectAll, KeyCommand.Copy, KeyCommand.Cut, KeyCommand.Clear, KeyCommand.Restore,
            KeyCommand.FieldStart, KeyCommand.FieldEnd, KeyCommand.SelectToStart, KeyCommand.SelectToEnd,
            KeyCommand.SwipeSelect, KeyCommand.StrokeHeng, KeyCommand.StrokeShu, KeyCommand.StrokePie,
            KeyCommand.StrokeDian, KeyCommand.StrokeZhe, KeyCommand.Singles, KeyCommand.Tone1, KeyCommand.Tone2, KeyCommand.Tone3, KeyCommand.Tone4,
            -> {}
        }
    }

    private val own = mapOf(
        KeyCommand.FilterKind to ::flipFilterKind, KeyCommand.Toolbar to { toolbar() }, KeyCommand.Panel to { panel() },
        // as the toolbar's
        KeyCommand.CursorLeft to { service.moveCharacter(right = false) },
        KeyCommand.CursorRight to { service.moveCharacter(right = true) },
        KeyCommand.CursorUp to { service.moveLine(up = true) }, KeyCommand.CursorDown to { service.moveLine(up = false) },
        KeyCommand.Kaomoji to { windowManager.attachWindow(PickerWindow.Key.Emoticon) },
        KeyCommand.ClipboardFavorites to { windowManager.attachWindow(ClipboardWindow(ClipboardPage.Favorites)) },
        KeyCommand.NewLine to ::newLine,
    )

    // never Return's own, which may send
    private fun newLine() {
        if (service.newlineCommits()) service.newLineOverEngine() else service.say(R.string.new_line_not_here)
    }

    // the bar's 调/笔 key, the page's and the lines on the keys all read it; said, as nothing else shows it with no page open
    private fun flipFilterKind() {
        val kind = AppPrefs.getInstance().internal.expandedFilterKind
        val tones = kind.getValue() != AppPrefs.FILTER_TONE
        kind.setValue(if (tones) AppPrefs.FILTER_TONE else AppPrefs.FILTER_STROKE)
        service.say(service.getString(if (tones) R.string.filter_kind_tones else R.string.filter_kind_strokes))
    }

    private class CuttingEditor(private val inner: InputEditor, private val cut: () -> Unit) : InputEditor by inner {
        override fun commitText(text: String, newCursorPosition: Int): Boolean {
            cut()
            return inner.commitText(text, newCursorPosition)
        }

        override fun deleteSurroundingText(before: Int, after: Int, inCodePoints: Boolean) {
            cut()
            inner.deleteSurroundingText(before, after, inCodePoints)
        }
    }

    companion object {
        /** The commands that are a tap of the toolbar's button. */
        private val BUTTONS = mapOf(
            KeyCommand.TradSimp to ToolbarButton.TradSimp,
            KeyCommand.FullWidth to ToolbarButton.FullWidth,
            KeyCommand.Punctuation to ToolbarButton.Punctuation,
            KeyCommand.Handwriting to ToolbarButton.Handwriting,
            KeyCommand.Floating to ToolbarButton.Floating,
            KeyCommand.OneHanded to ToolbarButton.OneHanded,
            KeyCommand.KeySound to ToolbarButton.KeySound,
            KeyCommand.KeyVibration to ToolbarButton.Vibration,
            KeyCommand.VoiceBoard to ToolbarButton.VoiceBoard,
        )

        /** What was typed is typed again on the same alone, as the host does it. */
        fun keyboardOf(im: String): ImKeyboards.TypedWith =
            RustImKeyboards.typedWith(im, AppPrefs.getInstance().keyboard.imKeyboards(), EngineState.shuangpinScheme)
    }
}
