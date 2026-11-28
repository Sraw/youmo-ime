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
    const val HENG = '\uF860'
    const val SHU = '\uF861'
    const val PIE = '\uF862'
    const val DIAN = '\uF863'
    const val ZHE = '\uF864'
    const val ANY = '\uF865'
    const val SPLIT = '\uF866'
    const val CLEAR = '\uF867'

    /** In [Strokes.KEYS]' order, then 通配, 分词, 重输. */
    const val CHARS = "$HENG$SHU$PIE$DIAN$ZHE$ANY$SPLIT$CLEAR"

    /** In a typed pattern: one stroke of any kind. */
    const val WILDCARD = '*'

    /** In a typed pattern: the next character's strokes begin. */
    const val SEPARATOR = '\''

    /** What [c], a screen key, puts in the pattern: a stroke's [Strokes.KEYS] letter, [WILDCARD] or [SEPARATOR]; null for 重输. */
    fun patternChar(c: Char): Char? = when (val i = CHARS.indexOf(c)) {
        in Strokes.KEYS.indices -> Strokes.KEYS[i]
        Strokes.KEYS.length -> WILDCARD
        Strokes.KEYS.length + 1 -> SEPARATOR
        else -> null
    }

    fun isScreenKey(c: Char): Boolean = c in CHARS
}
