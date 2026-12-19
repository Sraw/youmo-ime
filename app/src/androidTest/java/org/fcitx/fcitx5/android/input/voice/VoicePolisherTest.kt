/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.SystemClock
import android.util.Log
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The packaged tagger through OrtModel.runLongs (int64 in, three outputs) and the Rust vocabulary; only that it runs and does something. */
class VoicePolisherTest {

    @Test
    fun aFillerIsDroppedAndMarksComeOnTheDevice() {
        VoicePolisher.open().use { polisher ->
            val raw = "嗯我们明天早上九点出发吧你觉得怎么样"
            val start = SystemClock.elapsedRealtime()
            val labels = polisher.labels(raw.codePoints().toArray())
            Log.i("VoicePolisherTest", "${raw.length} chars in ${SystemClock.elapsedRealtime() - start} ms: $labels")
            assertEquals(listOf(raw.length, raw.length, raw.length), listOf(labels.op.size, labels.after.size, labels.num.size))
            // ops start keep, del (polish.rs): the filler is the tagger's to drop
            assertEquals("del", polisher.tags.ops[labels.op[0]])
            assertTrue(labels.toString(), labels.after.any { polisher.tags.afters[it].isNotEmpty() })
        }
    }

    @Test
    fun nothingTaggedIsNoLabels() {
        VoicePolisher.open().use { assertTrue(it.labels(IntArray(0)).op.isEmpty()) }
    }
}
