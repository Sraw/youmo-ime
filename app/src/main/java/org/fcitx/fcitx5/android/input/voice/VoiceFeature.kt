/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import androidx.annotation.VisibleForTesting
import androidx.core.content.ContextCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.data.pack.DeviceEngineSupport
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.input.InputView
import org.fcitx.fcitx5.android.input.fieldIdentity
import org.fcitx.fcitx5.android.input.voice.funasr.FunCalibration
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.manifest
import org.fcitx.fcitx5.android.utils.AppUtil
import timber.log.Timber

/** Its models are the optional voice pack's: without it a talk asks for it instead. */
object VoiceFeature {
    class Credit(val title: String, val licence: String, val url: String)

    /** Without the voice pack nothing happens (checked again here, the pack gone meanwhile, with a tip only). */
    fun hold(inputView: InputView, pointer: Int, commit: (String) -> Unit) {
        // a talk going on already (tapped, then the space held): that one goes on
        if (inputView.hold != null) return refused("a talk going on")
        // a hold is no place to open a page: said on the keyboard only
        if (!packReady(inputView.context, open = false)) return
        if (!permitted(inputView)) return
        VoiceHoldOverlay(inputView, pointer, commit).begin()
    }

    /** A space held for voice where it is none, silent by design: only the log says why. */
    fun notHeld(inPasswordField: Boolean) =
        refused(if (inPasswordField) PASSWORD else "pack ${named(PackStore.status(PackKind.VOICE))}")

    /** Stops the talk going on, or starts one. Not in a password field, nor while a hold is still being recognized. */
    fun tap(inputView: InputView, commit: (String) -> Unit) {
        when (val going = inputView.hold) {
            is VoiceTapOverlay -> going.micTapped()
            null -> if (inputView.service.inPasswordField) {
                refused(PASSWORD)
            } else if (packReady(inputView.context, open = true) && permitted(inputView)) {
                VoiceTapOverlay(inputView, commit).begin()
            }
            else -> refused("a held talk going on")
        }
    }

    /** One line a start refused, in every build: an exported log tells why nothing was seen. */
    internal fun refused(why: String) = Timber.i("voice refused: %s", why)

    private fun named(status: PackStatus) = when (status) {
        is PackStatus.Ready -> "ready"
        is PackStatus.NeedsUpdate -> "needs update"
        is PackStatus.NeedsNewerApp -> "needs a newer app"
        is PackStatus.Damaged -> "damaged"
        PackStatus.Missing -> "missing"
    }

    private fun packReady(context: Context, open: Boolean): Boolean {
        val status = PackStore.status(PackKind.VOICE)
        val tip = when (status) {
            is PackStatus.Ready -> return true
            is PackStatus.NeedsUpdate -> context.getString(R.string.pack_voice_needed_update, status.needed.oldest(status.manifest))
            // the app is what needs updating, not the pack
            is PackStatus.NeedsNewerApp -> context.getString(R.string.pack_voice_needed_app, status.manifest.version)
            is PackStatus.Damaged -> context.getString(R.string.pack_voice_damaged)
            PackStatus.Missing -> context.getString(R.string.pack_voice_needed)
        }
        refused("pack ${named(status)}")
        EngineNotices.tip(tip)
        if (open) AppUtil.launchMainToPacks(context)
        return false
    }

    private fun permitted(inputView: InputView): Boolean {
        val context = inputView.context
        if (ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) return true
        VoicePermissionActivity.start(context, inputView.service.startedField?.fieldIdentity())
        return false
    }

    /** The voice pack's models' and the voice libraries' in the APK; for no pack, both packs' models, either may come. */
    fun credits(context: Context, engine: String? = VoiceEngine.engine()): List<Credit> {
        val xasr = listOf(
            Credit(context.getString(R.string.voice_model_credit), "Apache-2.0", "https://github.com/Gilgamesh-J/X-ASR"),
            // the encoder's fine-tuning kept its English with LibriSpeech, whose licence asks for the notice
            Credit("LibriSpeech", "CC-BY-4.0", "https://www.openslr.org/12/"),
        )
        // Apache-2.0 asks the changes to be said: the pack's NOTICE says them too
        val enhanced = listOf(
            Credit(context.getString(R.string.voice_fun_model_credit), "Apache-2.0", "https://huggingface.co/FunAudioLLM/Fun-ASR-Nano-2512"),
            Credit(context.getString(R.string.voice_fun_llm_credit), "Apache-2.0", "https://huggingface.co/Qwen/Qwen3-0.6B"),
        )
        val models = when (engine) {
            VoiceEngine.XASR -> xasr
            VoiceEngine.FUN -> enhanced
            else -> xasr + enhanced
        }
        return models + listOf(
            // trained on data for non-commercial use only: either voice pack is licensed so, apart from the app. Its FineWeb-2
            // sentences are on the engine data's FineWeb-2 row (LicensesFragment)
            Credit(context.getString(R.string.voice_tagger_credit), "CC-BY-NC-SA-4.0", "https://creativecommons.org/licenses/by-nc-sa/4.0/"),
            Credit("MagicData-RAMC (Magic Data Technology)", "CC-BY-NC-ND-4.0", "https://www.openslr.org/123/"),
            Credit("RealTalk-CN (BAAI)", "CC-BY-NC-SA-4.0", "https://huggingface.co/datasets/BAAI/RealTalk-CN"),
            Credit("CS2W (Guo et al., EMNLP 2023; sentences from MagicData-RAMC)", "CC-BY-SA-4.0", "https://github.com/guozishan/CS2W"),
            Credit("AliMeeting (Alibaba DAMO Academy; Train set's transcripts, polished)", "CC-BY-SA-4.0", "https://www.openslr.org/119/"),
            Credit("Chinese ELECTRA (hfl/chinese-electra-180g-small-ex-discriminator)", "Apache-2.0", "https://github.com/ymcui/Chinese-ELECTRA"),
        ) + LIBRARIES
    }

    // in the APK whichever pack is there
    private val LIBRARIES = listOf(
        Credit("sherpa-onnx:2.0.4", "Apache-2.0", "https://github.com/k2-fsa/sherpa-onnx/blob/master/LICENSE"),
        // silero-vad's own silero_vad.onnx of v6.3, as it is
        Credit("silero-vad:v6.3", "MIT", "https://github.com/snakers4/silero-vad/blob/master/LICENSE"),
        // what sherpa-onnx is built with, in its library in the APK; its onnxruntime is credited with handwriting
        Credit("kaldi-native-fbank:1.23.3", "Apache-2.0", "https://github.com/csukuangfj/kaldi-native-fbank/blob/master/LICENSE"),
        Credit("kissfft", "BSD-3-Clause", "https://github.com/mborgerding/kissfft/blob/master/COPYING"),
        Credit("kaldi-decoder:0.6.5", "Apache-2.0", "https://github.com/k2-fsa/kaldi-decoder/blob/master/LICENSE"),
        Credit("kaldifst:1.9.2", "Apache-2.0", "https://github.com/k2-fsa/kaldifst/blob/master/LICENSE"),
        Credit("openfst:1.8.5", "Apache-2.0", "https://github.com/csukuangfj/openfst"),
        Credit("simple-sentencepiece:0.7", "Apache-2.0", "https://github.com/pkufool/simple-sentencepiece/blob/master/LICENSE"),
        Credit("utf8proc:2.12.0", "MIT", "https://github.com/JuliaStrings/utf8proc/blob/v2.12.0/LICENSE.md"),
        Credit("eigen:5.0.1", "MPL-2.0", "https://gitlab.com/libeigen/eigen/-/blob/master/COPYING.MPL2"),
        Credit("nlohmann/json:3.12.0", "MIT", "https://github.com/nlohmann/json/blob/develop/LICENSE.MIT"),
        // lib/funasr: the enhanced pack's runtime, built into the APK
        Credit("Fun-ASR runtime (runtime/llama.cpp):5df2b86", "Apache-2.0", "https://github.com/FunAudioLLM/Fun-ASR/blob/main/LICENSE"),
        Credit("llama.cpp/ggml:8086439a", "MIT", "https://github.com/ggml-org/llama.cpp/blob/master/LICENSE"),
        Credit("KleidiAI:1.24.0", "Apache-2.0", "https://github.com/ARM-software/kleidiai/blob/v1.24.0/LICENSES/Apache-2.0.txt"),
    )

    /** Whether the enhanced pack's runtime loads as last read ([funLoads]), null till then: the settings pages draw by it at once. */
    @Volatile
    internal var lastFunLoads: Boolean? = null

    @VisibleForTesting
    internal var funLoadsForTest: (() -> Boolean)? = null

    /** Loads the library: off the main thread. */
    fun funLoads(): Boolean = (funLoadsForTest?.invoke() ?: (DeviceEngineSupport.funCpuMissing() != null)).also { lastFunLoads = it }

    /** The home page's row: what the page holds while voice runs, else why it does not. */
    fun homeLine(context: Context, availability: VoiceAvailability): String = when (availability) {
        is VoiceAvailability.Usable -> context.getString(if (availability.enhanced) R.string.home_voice_enhanced else R.string.home_voice_basic)
        is VoiceAvailability.Unusable -> when (availability.reason) {
            VoiceAvailability.Reason.MISSING -> context.getString(R.string.home_voice_missing)
            VoiceAvailability.Reason.NEEDS_UPDATE -> context.getString(R.string.home_voice_needs_update, availability.version)
            VoiceAvailability.Reason.DAMAGED -> context.getString(R.string.home_voice_damaged)
            VoiceAvailability.Reason.NEEDS_APP -> context.getString(R.string.home_voice_needs_app, availability.version)
            VoiceAvailability.Reason.ENHANCED_UNLOADABLE -> context.getString(R.string.home_voice_fun_unloadable)
        }
    }

    /** The 语音包 row's line (语音输入): which voice pack, and for the enhanced one how this phone is estimated to keep up. */
    fun engineLine(
        context: Context,
        status: PackStatus = PackStore.status(PackKind.VOICE),
        funLoads: () -> Boolean = ::funLoads,
    ): String {
        val manifest = status.manifest ?: return context.getString(R.string.voice_engine_none)
        // the microphone refuses it: what the 资源包 card says, not 「当前」
        if (status !is PackStatus.Ready) {
            return context.getString(R.string.voice_engine_estimate, PackImports.name(context, manifest), PackImports.describe(context, status))
        }
        if (manifest.engine != VoiceEngine.FUN) return context.getString(R.string.voice_engine_xasr)
        if (!funLoads()) return context.getString(R.string.voice_fun_unavailable)
        val current = context.getString(R.string.voice_engine_fun)
        val streams = streams(VoiceFunCalibration.of(context).load(manifest.version)) ?: return current
        return context.getString(R.string.voice_engine_estimate, current, context.getString(if (streams) R.string.voice_estimate_stream else R.string.voice_estimate_parts))
    }

    /** Text while speaking if a tick of an 8 s part, the longest, takes a second at most; null: nothing learnt yet. */
    internal fun streams(state: FunCalibration.State): Boolean? =
        if (state.samples <= 0) null else state.tickMs0 + LONGEST_PART_S * state.tickMsPerS <= STREAM_TICK_MS

    private const val PASSWORD = "a password field"
    private const val LONGEST_PART_S = 8
    private const val STREAM_TICK_MS = 1000
}
