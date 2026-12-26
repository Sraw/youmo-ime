/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

import android.content.Context
import android.graphics.Rect
import android.view.View
import android.widget.Space
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustPopupItems
import org.fcitx.fcitx5.android.engine.rs.RustPopupKeys
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupScenes
import org.fcitx.fcitx5.android.scene.engine.PopupKeys
import kotlin.math.min

/** Placed by [RustPopupKeys], whose parameters these are. */
class PopupKeyboardUi(
    override val ctx: Context,
    theme: Theme,
    outerBounds: Rect,
    triggerBounds: Rect,
    onDismissSelf: PopupContainerUi.() -> Unit = {},
    minKeyWidth: Int,
    keyHeight: Int,
    lift: Int,
    private val keys: Array<String>,
    private val labels: Array<String>,
    split: Int = keys.size,
    private val asIs: Boolean = false,
    inRow: Int = -1,
    private val actions: List<KeyAction>? = null,
    opensOn: Int = -1,
    private val pencil: KeyAction? = null,
    private val onFocusMoved: (View) -> Unit = {},
    private val scenes: PopupScenes,
) : PopupContainerUi(ctx, theme, outerBounds, triggerBounds, onDismissSelf) {

    private val builder = scenes.builder()

    private val layout = RustPopupKeys(outerBounds.box, triggerBounds.box, keyHeight, lift, keys.size, split, inRow, pencil != null)

    private val sceneKeys: PopupKeys? =
        scenes.made("keys' size", builder?.popupKeys(labels.toList(), layout.columns, layout.room?.toDouble(), minKeyWidth.toDouble(), keyHeight.toDouble()))

    // not made (logged, nothing shown): still a width that fits, for the places worked out below
    val keyWidth: Int = sceneKeys?.width?.toInt() ?: layout.room?.let { min(minKeyWidth, it / layout.columns) } ?: minKeyWidth

    private val placed = layout.place(keyWidth, opensOn)

    override val offsetX get() = placed.x

    override val offsetY get() = placed.y

    internal val focusColumn: Int get() = placed.column

    internal val focusedKeyLeft: Int get() = offsetX + keyWidth * focusColumn

    private var focusedIndex = placed.first

    private val sceneView = sceneKeys?.let { made(it, focusedIndex) }?.let { first -> scenes.view(ctx).also { it.scene = first } }

    val unmade: Boolean get() = sceneView == null

    override val root: View = sceneView ?: Space(ctx)

    private fun made(keys: PopupKeys, focus: Int) = scenes.made("keys", builder?.popup(labels.toList(), placed.rows.map { it.toList() }, keys, focus))

    // false where it could not be remade: the focus stays, so a lift types the key drawn selected
    private fun drawScene(focus: Int): Boolean {
        val view = sceneView ?: return true
        view.scene = made(sceneKeys ?: return false, focus) ?: return false
        return true
    }

    override fun onChangeFocus(x: Float, y: Float) = moveFocus(placed, x, y, focusedIndex, ::drawScene) {
        focusedIndex = it
        onFocusMoved(root)
    }

    override fun onTrigger(): KeyAction? {
        if (focusedIndex == PopupFocus.PENCIL) return pencil
        actions?.let { return it.getOrNull(focusedIndex) }
        val key = keys.getOrNull(focusedIndex) ?: return null
        return if (asIs) KeyAction.CommitAction(key) else keyAction(key)
    }

    companion object {
        fun keyAction(key: String): KeyAction =
            if (RustPopupItems.typesAsKey(key)) KeyAction.HostKeyAction(key) else KeyAction.CommitAction(key)
    }

}
