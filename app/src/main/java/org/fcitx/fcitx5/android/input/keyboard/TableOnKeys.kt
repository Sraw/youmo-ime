/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustKeyRules
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.TableBoard
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.input.scene.SceneLetters
import org.fcitx.fcitx5.android.input.scene.TextBoardState

/**
 * A 码表 on a keyboard of several letters a key ([board]): what its keys show and send past their groups, as letter_board.rs
 * has it for HarmonyOS and iPhone. [changed]: the keys are to be drawn again.
 */
internal class TableOnKeys(private val board: () -> TableBoard, private val changed: () -> Unit) {

    private var im = ""

    // null: none said yet of the one shown
    private var table: TableKeyboard? = null

    private var scope: CoroutineScope? = null

    /** Whose session the keys are of now, for its 拼 and marks. */
    fun tell() {
        EngineState.tableBoard = board()
    }

    fun attached() {
        tell()
        scope = CoroutineScope(Dispatchers.Main.immediate + Job()).also { s -> s.launch { EngineState.tableKeyboard.collect(::show) } }
    }

    fun detached() {
        scope?.cancel()
        scope = null
        if (EngineState.tableBoard == board()) EngineState.tableBoard = null
    }

    fun typed(im: String) {
        this.im = im
        show(EngineState.tableKeyboard.value)
    }

    private fun show(state: TableKeyboard?) {
        // names alone: all the roots of three letters are too many for a key
        val shown = state?.takeIf { it.im == im && it.board == board() }?.atHeight(compact = true)
        if (shown == table) return
        table = shown
        changed()
    }

    fun state(state: TextBoardState): TextBoardState = state.copy(
        table = true,
        tableName = im.removePrefix("engine-"),
        tableLookUp = table?.lookUpKey ?: (im in InputMethodCatalog.TABLES && im != InputMethodCatalog.WUBI_PINYIN),
        tableExtra = table?.let { RustKeyRules.tableExtra(it.keys, "") },
        lookingUp = table?.lookingUp == true,
        roots = table?.labelled == true,
    )

    fun names(): Map<String, String> = SceneLetters.roots(table)

    /** 拼, and a mark of its code or a held letter as itself, which alone would be the 26 keys'; null for any other. */
    fun sent(action: KeyAction, source: KeyActionListener.Source): KeyAction? {
        if (action is KeyAction.SymAction && action.sym.sym == UNICODE + Keyboard.LOOKUP) return coded(Keyboard.tableLookUp(board()))
        val c = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull() ?: return null
        val held = source == KeyActionListener.Source.Popup
        // U among them: no 拆字 here
        if (held && c in 'A'..'Z') return KeyAction.CommitAction(c.toString())
        return if (held && c in 'a'..'z' || table?.keys?.contains(c) == true) asItself(c) else null
    }

    fun asItself(c: Char): KeyAction = coded(Keyboard.tableAsItself(board(), c))

    private fun coded(code: Int) = KeyAction.SymAction(KeySym(UNICODE + code), KeyStates.Virtual)
}
