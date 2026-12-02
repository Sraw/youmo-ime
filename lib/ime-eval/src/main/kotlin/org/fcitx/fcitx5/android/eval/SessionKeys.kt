/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.reading.Zhuyin
import java.io.File

/**
 * Evaluation sets' samples as the keys a keyboard types them by ([ExactReading]), for the session dumps' real-data
 * scripts (lib/engine-rs, specs/rust-engine.md), which cannot split pinyin themselves: `sp:<scheme>` 双拼 by a
 * [ShuangpinSet.SCHEMES] name, `g14` and `g18` full pinyin on the grouped keys, `zhuyin` and `dachen` (with `+tones`
 * each syllable's tone typed after it, from the data's tone table), and `misread`: each word [PinyinData.misreadings]
 * has, typed in full pinyin by each misreading (no set read). Samples a keyboard cannot type are left out.
 */
internal object SessionKeys {

    /** Each sample of the sets at [sets] (comma-separated) typed on [keyboard], as [EvalSet] lines. */
    fun write(data: PinyinData, keyboard: String, sets: String, out: Appendable) {
        val samples = if (keyboard == "misread") emptyList() else sets.split(',').flatMap { p -> File(p).useLines { EvalSet.parse(it) } }
        for (s in convert(data, keyboard, samples)) out.append(EvalSet.line(s)).append('\n')
    }

    fun convert(data: PinyinData, keyboard: String, samples: List<Sample>): List<Sample> {
        val name = keyboard.removeSuffix("+tones")
        return when {
            keyboard == "misread" -> misread(data)
            name.startsWith("sp:") -> ShuangpinSet.convert(samples, ShuangpinSet.SCHEMES[name.substring(3)] ?: error("no 双拼 scheme $name"))
            name == "g14" -> T9Set.convert(samples, keys = NineKeyLetters.G14)
            name == "g18" -> T9Set.convert(samples, keys = NineKeyLetters.G18)
            name == "zhuyin" || name == "dachen" -> zhuyin(data, samples, if (name == "zhuyin") ZhuyinKeys.NINE else ZhuyinKeys.DACHEN, keyboard.endsWith("+tones"))
            else -> error("no keyboard $keyboard")
        }
    }

    // as ZhuyinSet's, the tones the data's table gives the expected text
    private fun zhuyin(data: PinyinData, samples: List<Sample>, keys: NineKeyLetters, tones: Boolean): List<Sample> = samples.mapNotNull { sample ->
        val reading = ExactReading.of(sample) { !Syllables.spelling(it)[0].isUpperCase() } ?: return@mapNotNull null
        val syllables = reading.map { it.syllable }.toIntArray()
        val toned = if (tones) data.tones.tones(sample.expected, syllables) else null
        val input = StringBuilder()
        for ((k, syllable) in syllables.withIndex()) {
            val symbols = Zhuyin.of(syllable) ?: return@mapNotNull null
            for (c in symbols) input.append(if (keys == ZhuyinKeys.DACHEN) ZhuyinKeys.symbolCode(c) else keys.keysOf(c).firstOrNull() ?: return@mapNotNull null)
            toned?.get(k)?.toInt()?.takeIf { it in 1..5 }?.let { input.append(ZhuyinKeys.toneCode(it)) }
        }
        sample.copy(input = input.toString())
    }

    private fun misread(data: PinyinData): List<Sample> = data.misreadings.values.sortedBy { it.word }.flatMap { m ->
        m.misread.map { Sample(it.replace("'", ""), m.word, "misread") }
    }
}
