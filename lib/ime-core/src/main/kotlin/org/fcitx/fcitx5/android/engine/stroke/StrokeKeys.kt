/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

/**
 * 笔画's screen keys as its session reads them: private use, so a hardware `h` or `'` stays apart from the
 * screen's and an idle 分词 can type 、 while a hardware `'` is the app's.
 */
object StrokeKeys {
    /** The strokes as codes are kept: 横竖撇点折. */
    const val STROKES = "hspnz"

    const val SHOWN = "一丨丿丶乛"

    /** The table a character blocked under strokes typed in 笔画查字 is filed under. */
    const val BLOCK_TABLE = "strokes"

    fun shown(strokes: CharSequence) = strokes.map { SHOWN[STROKES.indexOf(it)] }.joinToString("")

    const val HENG = '\uF860'
    const val SHU = '\uF861'
    const val PIE = '\uF862'
    const val DIAN = '\uF863'
    const val ZHE = '\uF864'
    const val ANY = '\uF865'
    const val SPLIT = '\uF866'
    const val CLEAR = '\uF867'

    /** In [STROKES]' order, then 通配, 分词, 重输. */
    const val CHARS = "$HENG$SHU$PIE$DIAN$ZHE$ANY$SPLIT$CLEAR"

    /** In a typed pattern: one stroke of any kind. */
    const val WILDCARD = '*'

    /** In a typed pattern: the next character's strokes begin. */
    const val SEPARATOR = '\''
}
