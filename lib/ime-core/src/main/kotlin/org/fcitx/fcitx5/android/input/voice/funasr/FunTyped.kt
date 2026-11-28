/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceLive
import org.fcitx.fcitx5.android.input.voice.VoiceMarks
import org.fcitx.fcitx5.android.input.voice.VoiceQuiet

/** A closed block's untyped end, for the next to be recognized with: [prefix] what is typed of the audio from [from]. */
internal class FunHeld(val block: FunBlock, val tail: String, val prefix: String, val from: Long)

/** A resolved block to type: [raw] its text, [clean] already clean of blocked phrases, [hold] the next may take its end. */
internal class FunClosing(val block: FunBlock, val raw: String, val clean: Boolean, val hold: Boolean)

/**
 * What [FunTalk] types and shows, on the recognizer thread: a closing block's text with the end held before it, up to
 * its last clause if it holds its own end in turn, and the live text, each told to [out] only when it changed.
 */
internal class FunTyped(
    private val config: FunConfig,
    private val cleaning: FunClean,
    private val quiet: VoiceQuiet,
    private val out: FunTalk.Out,
) {
    private var shown = ""
    private var liveRaw = ""
    private var liveClean = ""

    /** What is not typed, the held end first (judged at its close). */
    fun live(all: String) {
        if (all != liveRaw) {
            liveRaw = all
            liveClean = cleaning.acrossSeam(all)
        }
        val text = liveClean
        if (text != shown) {
            shown = text
            out.live(text)
        }
    }

    fun closed(text: String, held: Boolean = false) {
        if (text.isNotEmpty() || shown.isNotEmpty()) out.closed(text, held)
        shown = ""
    }

    /** [c] typed, with [before]'s end, the block before's held for it if any; what it holds in turn. */
    fun close(c: FunClosing, before: FunHeld?): FunHeld? {
        val b = c.block
        val own = (if (c.clean) c.raw else cleaning.clean(c.raw)).let { if (quiet.keeps(it, b.from, b.to)) it else "" }
        // held for: a seam or, too long or not fitting, a downgrade
        b.seamable = before != null
        val text = when {
            before == null -> own
            own.isEmpty() -> before.tail
            b.seamed -> own
            else -> cleaning.joinedAtSeam(before.tail, own)
        }
        if (!c.hold || text.isEmpty()) {
            closed(text)
            return null
        }
        // where its own text starts: not known once a blocked phrase across the seam was cleaned
        val ownFrom = if (own.isNotEmpty() && text.endsWith(own)) text.length - own.length else -1
        val end = typedEnd(b, before, text, ownFrom)
        val head = text.substring(0, end)
        if (head.isNotEmpty()) closed(head, held = true)
        val tail = text.substring(end)
        // what is typed of the audio a seam of the next would start from: after a join typed past the held end, only
        // this one's own, from its start; else (a seam, or the held end not all typed) back to the held one's start
        return when {
            before == null -> FunHeld(b, tail, head, b.from)
            !b.seamed && ownFrom in 0..end -> FunHeld(b, tail, text.substring(ownFrom, end), b.from)
            else -> FunHeld(b, tail, VoiceLive.join(before.prefix, head), before.from)
        }
    }

    // up to its last clause; after a join no seam of the next can reach back past, the held end is final and typed too
    private fun typedEnd(b: FunBlock, before: FunHeld?, text: String, ownFrom: Int): Int {
        val settled = VoiceLive.settledEnd(text.trimEnd { it in VoiceMarks.JOINING || it.isWhitespace() })
        val alone = before != null && !b.seamed && ownFrom >= 0 && b.to - before.from > config.seamMaxMs * config.sampleRate / 1000
        return if (alone) maxOf(settled, ownFrom) else settled
    }
}
