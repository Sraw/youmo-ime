/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFailure
import org.fcitx.fcitx5.android.funasr.FunAsr
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

/** How the native results reach FunTalk; no library loaded (FunAsr.Result is plain data). */
class FunEngineTest {

    private fun result(text: String, code: Int, hitCap: Boolean = false) =
        FunAsr.Result(text, code, 1f, 2f, 3f, 4, 0, 0, hitCap, false)

    @Test
    fun aResultIsTheTextAndItsTimeAnAbortIsNullAFailureThrows() {
        val ok = FunEngine.funResult(result("你好", 6, hitCap = true), 120)!!
        assertEquals("你好", ok.text)
        assertEquals(120, ok.ms)
        assertEquals(true, ok.hitCap)
        assertEquals("", FunEngine.funResult(result("", 0), 5)!!.text)
        assertNull(FunEngine.funResult(result("", FunAsr.ABORTED), 5))
        assertThrows(IllegalStateException::class.java) { FunEngine.funResult(result("", FunAsr.ERROR), 5) }
    }

    @Test
    fun theTokenCapIsFourAndEightASecond() {
        fun row(why: String, samples: Int, want: Int) = why to { assertEquals(why, want, FunEngine.maxTokens(samples)) }
        assertRows(
            row("nothing heard", 0, 4),
            row("half a second: rounded down", 8_000, 8),
            row("one second", 16_000, 12),
            row("an 8 s part", 128_000, 68),
            row("a 20 s block", 320_000, 164),
        )
    }

    @Test
    fun theEnhancedPacksLibraryNotLoadingIsSaidAsSuchNotAsTheModels() = assertRows(
        "the first load: the class's init failing" to {
            assertEquals(RsFailure.FUN_UNAVAILABLE, loadFailure(ExceptionInInitializerError(UnsatisfiedLinkError("funasr-jni")), VoiceEngine.FUN))
        },
        "later loads: the class gone" to { assertEquals(RsFailure.FUN_UNAVAILABLE, loadFailure(NoClassDefFoundError("FunAsr"), VoiceEngine.FUN)) },
        "a model file the runtime refused" to { assertEquals(RsFailure.NO_MODEL, loadFailure(IllegalStateException("encoder"), VoiceEngine.FUN)) },
        "the basic pack's library" to { assertEquals(RsFailure.NO_MODEL, loadFailure(UnsatisfiedLinkError("sherpa"), VoiceEngine.XASR)) },
    )
}
