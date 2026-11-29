/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.voice.funasr.FunCalibration
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Which voice pack's engine runs a talk and what the app says of it; the native models are not loaded here. */
@RunWith(RobolectricTestRunner::class)
class VoiceEngineSwitchTest {

    private val context = ApplicationProvider.getApplicationContext<Context>()

    private fun voice(engine: String? = null, version: Int = 1, format: Int = 1) = PackStatus.Ready(
        if (engine == null) PackManifest(PackKind.VOICE, version, format, emptyList())
        else PackManifest(PackKind.VOICE, version, format, emptyList(), engine = engine),
    )

    @Test
    fun theReadyPacksEngineRunsAndAFormatOnePackIsXasrs() {
        fun row(why: String, status: PackStatus, want: String?) = why to { assertEquals(why, want, engineOf(status)) }
        assertRows(
            row("a format 1 pack names no engine: the basic one", voice(), VoiceEngine.XASR),
            row("the enhanced pack", voice(VoiceEngine.FUN, format = 2), VoiceEngine.FUN),
            row("no pack", PackStatus.Missing, null),
        )
    }

    @Test
    fun theKeysPageSaysWhichVoiceAndForTheEnhancedOneHowThisPhoneKeepsUp() {
        fun row(why: String, status: PackStatus, want: String, loads: Boolean = true) =
            why to { assertEquals(why, want, VoiceFeature.engineLine(context, status) { loads }) }
        val fun3 = voice(VoiceEngine.FUN, version = 3, format = 2)
        val old = PackRequirement(1..2, mapOf(VoiceEngine.FUN to 4, PackKind.VOICE.engine to 4))
        // the pack's name and the 资源包 card's words for it
        fun unusable(name: Int, card: String) = context.getString(R.string.voice_engine_estimate, context.getString(name), card)
        assertRows(
            row("none", PackStatus.Missing, context.getString(R.string.voice_engine_none)),
            row("basic", voice(), context.getString(R.string.voice_engine_xasr)),
            row("enhanced, nothing learnt yet: no estimate", fun3, context.getString(R.string.voice_engine_fun)),
            row("enhanced, its runtime not in this APK (x86_64): unavailable", fun3, context.getString(R.string.voice_fun_unavailable), loads = false),
            // the microphone refuses these: not 「当前」, as the 资源包 card says
            row("damaged", PackStatus.Damaged(fun3.manifest), unusable(R.string.pack_voice_fun, context.getString(R.string.pack_status_damaged, 3))),
            row(
                "needs updating", PackStatus.NeedsUpdate(fun3.manifest, old),
                unusable(R.string.pack_voice_fun, context.getString(R.string.pack_status_needs_update, 4, 3)),
            ),
            row(
                "for a newer app", PackStatus.NeedsNewerApp(voice().manifest, old),
                unusable(R.string.pack_voice_basic, context.getString(R.string.pack_status_needs_app, 1)),
            ),
        )
        VoiceFunCalibration.of(context).save(3, FunCalibration.State(200.0, 50.0, 100.0, 4))
        assertEquals(
            context.getString(R.string.voice_engine_estimate, context.getString(R.string.voice_engine_fun), context.getString(R.string.voice_estimate_stream)),
            VoiceFeature.engineLine(context, fun3) { true },
        )
    }

    @Test
    fun anEightSecondPartsTickWithinASecondStreams() {
        assertEquals(null, VoiceFeature.streams(FunCalibration.State.NONE))
        assertEquals(true, VoiceFeature.streams(FunCalibration.State(200.0, 100.0, 0.0, 1)))
        assertEquals(false, VoiceFeature.streams(FunCalibration.State(200.0, 101.0, 0.0, 1)))
    }

    @Test
    fun theLicencesNameTheInstalledPacksModelsAndEitherWithoutOne() {
        fun names(engine: String?) = VoiceFeature.credits(context, engine).map { it.title }
        val xasr = context.getString(R.string.voice_model_credit)
        val enhanced = context.getString(R.string.voice_fun_model_credit)
        val qwen = context.getString(R.string.voice_fun_llm_credit)
        assertTrue(xasr in names(VoiceEngine.XASR))
        assertFalse(enhanced in names(VoiceEngine.XASR))
        assertTrue(enhanced in names(VoiceEngine.FUN) && qwen in names(VoiceEngine.FUN))
        assertFalse(xasr in names(VoiceEngine.FUN))
        assertTrue(listOf(xasr, enhanced, qwen).all { it in names(null) })
        // the libraries are in the APK whichever pack is there
        assertTrue(names(VoiceEngine.FUN).any { it.startsWith("llama.cpp") } && names(VoiceEngine.XASR).any { it.startsWith("sherpa-onnx") })
        assertTrue(listOf(VoiceEngine.XASR, VoiceEngine.FUN, null).all { e -> names(e).any { it.startsWith("silero-vad") } })
        val tagger = context.getString(R.string.voice_tagger_credit)
        assertTrue(listOf(VoiceEngine.XASR, VoiceEngine.FUN, null).all { e -> tagger in names(e) && names(e).any { it.startsWith("MagicData-RAMC") } })
    }
}
