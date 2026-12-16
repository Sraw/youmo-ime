/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.InputMethodCatalog

/** Whether 笔画筛选's strokes are drawn on the keys now. */
object StrokeDraws {
    /**
     * 笔画筛选 [chosen], no password's field (an address's draws: a file name may be one), pinyin composing (no temp mode),
     * an input method and keyboard that filter.
     */
    @Suppress("LongParameterList")
    fun keys(chosen: Boolean, password: Boolean, composing: Boolean, tempMode: Boolean, im: String, filters: Boolean): Boolean =
        chosen && !password && composing && !tempMode && InputMethodCatalog.filtersByStrokes(im) && filters
}
