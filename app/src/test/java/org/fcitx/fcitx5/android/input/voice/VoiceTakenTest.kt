/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.rs.RustEditing.Taken
import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceTakenTest {
    private data class Row(val why: String, val how: Taken, val text: String, val typed: String?, val offered: String?, val shown: String = "你好")

    @Test
    fun whatTheAppTookIsNeitherTypedNorOfferedAgain() = assertRows(
        *listOf(
            Row("not taken: all of it", Taken.AWAY, "你好。", typed = "你好。", offered = "你好。"),
            Row("sent: its mark alone is nothing", Taken.GONE, "你好。", typed = null, offered = null),
            Row("sent: what had not shown", Taken.GONE, "你好世界。", typed = "世界。", offered = "世界。"),
            Row("in the field: its mark goes behind it, but is nothing to offer another", Taken.LEFT, "你好。", typed = "。", offered = null),
            Row("in the field: a letter outside the BMP is one", Taken.LEFT, "你好𠮷", typed = "𠮷", offered = "𠮷"),
            Row("in the field, written another way by the end: the user puts it in, or not", Taken.LEFT, "您好世界。", typed = null, offered = "您好世界。"),
            Row("sent, written another way by the end", Taken.GONE, "您好世界。", typed = null, offered = "您好世界。"),
            Row("sent with the mark a chat drops", Taken.GONE, "你好", typed = null, offered = null, shown = "你好。"),
            Row("in the field with the mark a chat drops", Taken.LEFT, "你好", typed = "", offered = null, shown = "你好。"),
            Row("sent with another mark", Taken.GONE, "你好。", typed = null, offered = null, shown = "你好，"),
            Row("in the field with another mark: no second", Taken.LEFT, "你好。", typed = "", offered = null, shown = "你好，"),
            Row("in the field with a mark, more said behind another", Taken.LEFT, "你好，世界。", typed = "世界。", offered = "世界。", shown = "你好。"),
            Row("in the field with a mark, English said on behind another: its space stays", Taken.LEFT, "Hello, how are you.", typed = " how are you.", offered = "how are you.", shown = "Hello."),
            Row("in the field with a mark and its space: no second", Taken.LEFT, "Hello, how are you.", typed = "how are you.", offered = "how are you.", shown = "Hello. "),
            Row("sent with a mark, English said on behind another: no space before it", Taken.GONE, "Hello, how are you.", typed = "how are you.", offered = "how are you.", shown = "Hello."),
            Row("sent with the space marks are written as", Taken.GONE, "你好", typed = null, offered = null, shown = "你好 "),
        ).map { row ->
            row.why to {
                val taken = VoiceTaken(row.shown, sensitive = false, how = row.how)
                assertEquals(row.typed to row.offered, taken.rest(row.text, inField = true) to taken.rest(row.text, inField = false))
            }
        }.toTypedArray(),
    )
}
