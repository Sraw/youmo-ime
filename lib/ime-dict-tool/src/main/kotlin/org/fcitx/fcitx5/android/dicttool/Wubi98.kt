/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import org.fcitx.fcitx5.android.engine.data.SourceException

/**
 * 98五笔小组's table (98wubi-tables' `98五笔含词表-【单义】.txt`: UTF-16 with a BOM, `text<TAB>code` a line) as the fcitx
 * text table `table` compiles, in its order. The header is libime's wbx.txt's: 98 keeps 86's keys, length and 组词规则
 * (fcitx5-table-extra's wubi98.txt has them alike). [pinyin]: libime wbpy.txt's lines, whose `@` entries make 五笔拼音.
 */
internal object Wubi98 {

    private const val KEYS = "abcdefghijklmnopqrstuvwxy"

    private fun header(pinyinLength: Int) = """
        ;fcitx 版本 0x03 码表文件
        键码=$KEYS
        码长=4
        拼音=@
        拼音长度=$pinyinLength
        [组词规则]
        e2=p11+p12+p21+p22
        e3=p11+p21+p31+p32
        a4=p11+p21+p31+n11
        [数据]
    """.trimIndent()

    // wbx.txt's and wbpy.txt's
    private const val CODE_LENGTH = 4
    private const val PINYIN_LENGTH = 12

    /** Writes [source]'s entries to [out]; how many. */
    fun convert(source: ByteArray, name: String, pinyin: Sequence<String>?, out: Appendable): Int {
        out.appendLine(header(if (pinyin == null) CODE_LENGTH else PINYIN_LENGTH))
        var entries = 0
        text(source, name).lineSequence().forEachIndexed { i, raw ->
            val line = raw.removeSuffix("\r")
            if (line.isEmpty()) return@forEachIndexed
            val fields = line.split('\t')
            fun bad(what: String): Nothing = throw SourceException(name, i + 1, what)
            if (fields.size != 2) bad("not text<TAB>code: $line")
            val (text, code) = fields
            if (text.isEmpty() || text.any(Char::isWhitespace)) bad("no text or a space in it: $line")
            if (code.length !in 1..CODE_LENGTH || code.any { it !in KEYS }) bad("not a code of $KEYS: $line")
            out.append(code).append(' ').appendLine(text)
            entries++
        }
        pinyin?.filter { it.startsWith('@') }?.forEach(out::appendLine)
        return entries
    }

    // UTF-16 by its BOM, as the table is saved: without one the byte order is a guess
    private fun text(bytes: ByteArray, name: String): String {
        val first = bytes.getOrNull(0)?.toInt()?.and(0xff)
        val second = bytes.getOrNull(1)?.toInt()?.and(0xff)
        val charset = when {
            first == 0xff && second == 0xfe -> Charsets.UTF_16LE
            first == 0xfe && second == 0xff -> Charsets.UTF_16BE
            else -> throw SourceException(name, 1, "not UTF-16 with a byte order mark")
        }
        return String(bytes, 2, bytes.size - 2, charset)
    }
}
