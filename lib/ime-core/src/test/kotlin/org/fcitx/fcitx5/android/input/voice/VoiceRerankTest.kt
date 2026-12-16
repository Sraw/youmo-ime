/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceRerankTest {

    @Test
    fun readAsItIsReadAloud() {
        assertEquals("你好world2", VoiceRerank.bare("你好， world 2。"))
        assertEquals("说好", VoiceRerank.bare("说：“好”！"))
        // a symbol is read, as Unicode has them: + is one, % punctuation
        assertEquals("1+15", VoiceRerank.bare("1+1，5%。"))
        // nor the seam's mark (a format character, not punctuation): it is never typed
        assertEquals("我们去公园", VoiceRerank.bare("我们去${VoiceMarks.SEAM}公园"))
    }
}
