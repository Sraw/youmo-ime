/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustKeyRules
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayout
import org.fcitx.fcitx5.android.input.keys.KeyListsCache
import org.fcitx.fcitx5.android.utils.AppUtil

/** The pencil over the long press of the key [ref] of [layout]: none before the first unlock (no app yet), nor where a later version's lists are left alone. */
internal fun pencilOn(keys: KeyResolving, ref: String, layout: SceneLayout?): KeyAction.EditListAction? {
    val name = keys.nameOf(ref) ?: return null
    if (layout == null || FcitxApplication.getInstance().isDirectBootMode || KeyListsCache.user.run { versionNow; newer }) return null
    return KeyAction.EditListAction(name, layout.own).takeIf { RustKeyRules.editsList(name, layout.tabbed) }
}

/** The pencil for a screen reader. */
internal fun editAction(context: Context, keys: KeyResolving, ref: String, layout: SceneLayout?): KeyboardCanvasView.Action? {
    val edit = pencilOn(keys, ref, layout)?.takeIf { keys.lists(ref) } ?: return null
    return KeyboardCanvasView.Action(KeyboardCanvasView.EDIT_LIST, context.getString(R.string.a11y_edit_key_list)) {
        AppUtil.launchMainToKeyList(context, edit.name, edit.layout)
    }
}

internal fun KeyDef.Popup.Keyboard.Resolved.withPencil(pencil: KeyAction?) = KeyDef.Popup.Keyboard.Resolved(actions, labels, split, inRow, focus, live, pencil, centred)

/** Whether [action] was the pencil, whose editor is then on its way. */
internal fun openedList(context: Context, action: KeyAction): Boolean =
    (action as? KeyAction.EditListAction)?.also { AppUtil.launchMainToKeyList(context, it.name, it.layout) } != null
