/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.data.pack.AppData
import org.fcitx.fcitx5.android.data.pack.DataSource
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLabels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPolishTags
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPolishVocab
import org.fcitx.fcitx5.android.engine.rs.ffi.voicePolishBest
import org.fcitx.fcitx5.android.handwriting.OrtModel
import org.json.JSONArray
import org.json.JSONObject

/**
 * The polish tagger's model, run on the thread that asks, the recognizer's, for the talk's stream (`polish.rs`), which
 * reads its labels; [close] when done.
 */
class VoicePolisher private constructor(
    private val model: OrtModel,
    private val vocab: RsPolishVocab,
    val tags: RsPolishTags,
) : AutoCloseable {

    /** A label each of [text]'s code points. */
    fun labels(text: IntArray): RsLabels {
        if (text.isEmpty()) return RsLabels(emptyList(), emptyList(), emptyList())
        val ids = vocab.encode(text.asList()).toLongArray()
        // by position, as exported: out of order, rows() fails loudly
        val (op, after, num) = model.runLongs(ids, longArrayOf(1, ids.size.toLong()))
        return RsLabels(
            rows(op, text.size, tags.ops.size),
            rows(after, text.size, tags.afters.size),
            rows(num, text.size, tags.nums.size),
        )
    }

    // the export leaves [CLS] and [SEP]'s out already
    private fun rows(out: OrtModel.Output, n: Int, width: Int): List<Int> {
        check(out.shape.contentEquals(longArrayOf(1, n.toLong(), width.toLong()))) { "output of shape ${out.shape.toList()}, not [1, $n, $width]" }
        return checkNotNull(voicePolishBest(out.values, n.toUInt(), width.toUInt()))
    }

    override fun close() {
        model.close()
        vocab.close()
    }

    companion object {
        private const val DIR = "voice"
        private const val THREADS = 2

        /** Off the main thread; [data]: the voice pack's files, those of one pack for the recognizer's too. */
        fun open(data: DataSource = AppData): VoicePolisher {
            val json = JSONObject(data.open("$DIR/polish-tagger.json").bufferedReader().use { it.readText() })
            val tags = RsPolishTags(json.getJSONArray("ops").strings(), json.getJSONArray("after").strings(), json.getJSONArray("num").strings(), guard = true)
            // before the model: a json that does not read leaves no native session open
            val vocab = RsPolishVocab(json.getJSONArray("vocab").strings(), json.getLong("cls"), json.getLong("sep"), json.getLong("unk"))
            var model: OrtModel? = null
            try {
                model = OrtModel.open(data.map("$DIR/polish-tagger.ort"), THREADS)
                return VoicePolisher(model, vocab, tags)
            } finally {
                if (model == null) vocab.close()
            }
        }

        private fun JSONArray.strings() = List(length()) { getString(it) }
    }
}
