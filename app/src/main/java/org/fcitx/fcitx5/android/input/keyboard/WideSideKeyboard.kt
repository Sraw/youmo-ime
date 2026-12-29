/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.annotation.SuppressLint
import android.content.Context
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneEnvs
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayout
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.look.ThemeLook

/** The side area beside a docked narrow keyboard on a large screen: a board of ordinary keys (`wide-pad`, `wide-columns`). */
@SuppressLint("ViewConstructor")
class WideSideKeyboard(ctx: Context, theme: Theme, val layout: String) : BaseKeyboard(ctx, theme, layout) {

    // last: the scene reads the keyboard's state
    init {
        drawKeysWithScene(layout)
    }

    // the columns' marks as they type
    override fun sceneEnv(look: ThemeLook, layout: SceneLayout, width: Int, height: Int): Env =
        SceneEnvs.of(this, look, theme.isDark, width, height, Input(), texts = Texts(punctuation = keysPunctuation), marks = keyMarks(layout))

    companion object {
        const val PAD = "wide-pad"
        const val COLUMNS = "wide-columns"
    }
}
