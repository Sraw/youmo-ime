/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.lattice.Candidate
import org.fcitx.fcitx5.android.engine.lattice.Decoding
import org.fcitx.fcitx5.android.engine.lattice.PinyinDecoder
import org.fcitx.fcitx5.android.engine.lattice.WordScorer
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter

/**
 * Full pinyin's candidates for each input, in the lines lib/engine-rs's `youmo-engine dump` writes: the Rust
 * engine is held to this byte for byte (specs/rust-engine.md). Scores as their float bits.
 */
internal object DecodeDump {
    fun run(data: PinyinData, inputs: Sequence<String>, typos: Boolean, out: Appendable) {
        val segmenter = PinyinSegmenter(typos = typos)
        val decoder = PinyinDecoder(data.dictionary, data.vocabulary, WordScorer.of(data.model))
        for (input in inputs.map(String::trim).filter(String::isNotEmpty)) {
            // from scratch: the Rust decoder does not build on the last key's decode yet
            decoder.reset()
            write(out, input, decoder.decode(segmenter.segment(input)))
        }
    }

    fun write(out: Appendable, input: String, decoding: Decoding) {
        out.append('#').append(input).append('\n')
        decoding.sentences.forEachIndexed { i, c ->
            out.append("S\t$i\t${c.text}\t${bits(c)}\t${c.words.joinToString(",")}\t${c.ends.joinToString(",")}\n")
        }
        decoding.words.forEachIndexed { i, c ->
            out.append("W\t$i\t${c.text}\t${c.end}\t${bits(c)}\t${c.words.joinToString(",")}\n")
        }
    }

    private fun bits(c: Candidate) = "%08x".format(java.lang.Float.floatToRawIntBits(c.score))
}
