/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

object FullWidth {
    /** `sCornerTrans`: U+0020–U+007E's full-width forms, all in the BMP. */
    private const val TABLE = "　！＂＃￥％＆＇（）＊＋，－．／０１２３４５６７８９：；＜＝＞？＠" +
        "ＡＢＣＤＥＦＧＨＩＪＫＬＭＮＯＰＱＲＳＴＵＶＷＸＹＺ［＼］＾＿｀" +
        "ａｂｃｄｅｆｇｈｉｊｋｌｍｎｏｐｑｒｓｔｕｖｗｘｙｚ｛｜｝～"

    /** Characters above space within the table. */
    fun convert(text: String): String = buildString(text.length) {
        var i = 0
        while (i < text.length) {
            val c = text.codePointAt(i)
            if (c > KeySyms.SPACE && c - KeySyms.SPACE < TABLE.length) append(TABLE[c - KeySyms.SPACE]) else appendCodePoint(c)
            i += Character.charCount(c)
        }
    }
}
