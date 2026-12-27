/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.scene.look.KeyKind

/** A layout's keys in little for its card, drawn as a theme's card (ThemeThumbnailKeys): from the scene on an upright phone, a number board's first pad, a slot as a function key ([SceneFiles.layoutCells]). */
object LayoutThumbnail {
    /** Sides as shares of the board (0 to 1). */
    data class Cell(val left: Float, val top: Float, val right: Float, val bottom: Float, val kind: KeyKind)

    internal fun kind(kind: String): KeyKind = when (kind) {
        "letter" -> KeyKind.Letter
        "space" -> KeyKind.Space
        "enter" -> KeyKind.Enter
        else -> KeyKind.Function
    }
}
