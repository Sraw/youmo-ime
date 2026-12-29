/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.engine.InputMethodCatalog

/** `{sp-keys:}`'s and `{sp-hint:}`'s texts, for a scene's env: 双拼's scheme's, none for another input method. */
class SchemeTexts {
    private var drawn: Map<String, String> = emptyMap()

    private fun now(im: String) = if (im == InputMethodCatalog.SHUANGPIN) EngineState.shuangpinHints else emptyMap()

    fun toDraw(im: String): Map<String, String> = now(im).also { drawn = it }

    /** Since the last [toDraw]. */
    fun moved(im: String) = drawn !== now(im)
}
