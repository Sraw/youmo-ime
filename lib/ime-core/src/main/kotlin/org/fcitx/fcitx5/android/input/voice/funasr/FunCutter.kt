/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/** Samples [from] to [to] (-1 while it goes on) of one part, ticked as it grows and recognized again when it ends. */
class FunPart internal constructor(val from: Long, block: FunBlock) {
    var to = -1L
        internal set
    var block = block
        internal set
    val ended get() = to >= 0

    /** The last tick's text, or the part end's once [final]. */
    internal var text = ""
    internal var final = false
    internal var lastTickAt = from
    internal var ticks = 0
    /** Ended by the soft cut, so a tick past [to] holds the next part's words. */
    internal var cutInSpeech = false
    /** Its end recognized as its block's whole would be (blocked phrases cleaned), for a block of this part alone. */
    internal var whole: String? = null
    /** The blocked phrases that [whole] had taken out, to recognize it again without. */
    internal var blocked = emptyList<String>()
}

/** Segments under [FunConfig.blockPauseMs] apart, recognized whole once it [ended]; its text replaces its parts'. */
class FunBlock internal constructor(val from: Long) {
    var to = -1L
        internal set
    val ended get() = to >= 0
    val parts = ArrayList<FunPart>()

    internal var whole: String? = null
    internal var aborts = 0

    /** [whole] came with the untyped end of the block before ([FunTalk]'s seam); [seamable]: that end was held for it. */
    internal var seamed = false
    internal var seamable = false

    /** Shown as typed: [Out][FunTalk.Out]'s closed got it. */
    internal var closed = false
}

/**
 * Cuts the talk as silero's odds come, a window at a time, in samples from the opening: speech of [FunConfig.minSpeechMs]
 * at [FunConfig.threshold] (once begun, down to [FunConfig.holdThreshold]) starts a segment [FunConfig.leadMs] early, a
 * [FunConfig.pauseMs] pause ends it [FunConfig.padMs] in; a part longer than [FunConfig.partMs] is cut at its quietest
 * window of the [FunConfig.softCutMs] before; a block ends after a [FunConfig.blockPauseMs] pause in speech, or before
 * the segment that takes it past [FunConfig.blockMs].
 */
class FunCutter(
    private val config: FunConfig,
    private val partEnded: (FunPart) -> Unit,
    private val blockEnded: (FunBlock) -> Unit,
) {
    private fun samples(ms: Long) = ms * config.sampleRate / 1000

    private val minSpeech = samples(config.minSpeechMs)
    private val pause = samples(config.pauseMs)
    private val pad = samples(config.padMs)
    private val lead = samples(config.leadMs)
    private val partLength = samples(config.partMs)
    private val softCut = samples(config.softCutMs)
    private val blockPause = samples(config.blockPauseMs)
    private val blockLength = samples(config.blockMs)

    // every window's end and odds, for the soft cut to look back over
    private var ends = LongArray(INITIAL)
    private var probs = FloatArray(INITIAL)
    private var windows = 0

    /** Samples so far. */
    var at = 0L
        private set

    val blocks = ArrayList<FunBlock>()

    /** The part being said, if a segment is under way. */
    var open: FunPart? = null
        private set

    /** Where speech started that is not yet long enough to be a segment. */
    var speechFrom: Long? = null
        private set

    private var segmentFrom = 0L
    private var silenceFrom: Long? = null

    /** The open part's speech has paused: it ends within [FunConfig.pauseMs] unless speech comes back. */
    val paused get() = silenceFrom != null

    // where the segment before ended, in the open block or the last one, and where its speech did
    private var lastEnd: Long? = null
    private var lastSpoke = 0L
    private var block: FunBlock? = null

    fun window(n: Int, prob: Float) {
        val start = at
        at += n
        remember(prob)
        val speech = prob >= config.threshold || (open != null || speechFrom != null) && prob >= config.holdThreshold
        if (open == null) {
            if (!speech) {
                speechFrom = null
            } else {
                val from = speechFrom ?: start.also { speechFrom = it }
                if (at - from >= minSpeech) {
                    begin(from)
                    return
                }
            }
            closeBlockAfterPause()
            return
        }
        if (speech) {
            silenceFrom = null
        } else if (silenceFrom == null) {
            silenceFrom = start
        }
        val silent = silenceFrom
        if (silent != null && at - silent >= pause) {
            // the odds fall before a soft last syllable has: without the pad after, its tail was left out
            endSegment(minOf(silent + pad, at), silent)
            return
        }
        val part = open!!
        if (at - part.from >= partLength) softCut(part)
        if (at - block!!.from > blockLength) capBlock()
    }

    /** The release: what is under way ends here, speech too short for a segment included. */
    fun end() {
        if (open == null) speechFrom?.let { begin(it) }
        if (open != null) endSegment(at)
        block?.let { closeBlock(it, lastEnd!!) }
    }

    private fun begin(from: Long) {
        speechFrom = null
        val start = maxOf(from - lead, lastEnd ?: 0L, 0L)
        val current = block ?: FunBlock(start).also {
            block = it
            blocks += it
        }
        segmentFrom = start
        silenceFrom = null
        open = FunPart(start, current).also { current.parts += it }
    }

    private fun endSegment(end: Long, spoke: Long = end) {
        val part = open!!
        open = null
        silenceFrom = null
        // a window of silence cut by the soft cut at its very end leaves an empty part
        part.to = maxOf(end, part.from)
        lastEnd = part.to
        lastSpoke = maxOf(spoke, part.from)
        partEnded(part)
    }

    private fun closeBlockAfterPause() {
        val current = block ?: return
        val end = lastEnd ?: return
        val from = speechFrom
        // the pause is the speaker's, not the pad's
        if (at - lastSpoke >= blockPause && (from == null || from - lastSpoke >= blockPause)) closeBlock(current, end)
    }

    private fun closeBlock(current: FunBlock, end: Long) {
        current.to = end
        block = null
        blockEnded(current)
    }

    private fun softCut(part: FunPart) {
        val after = part.from + partLength - softCut
        var best = -1
        var i = windows - 1
        while (i >= 0 && ends[i] > after) {
            if (best < 0 || probs[i] < probs[best]) best = i
            i--
        }
        val cut = if (best >= 0) ends[best] else at
        part.to = cut
        part.cutInSpeech = true
        partEnded(part)
        open = FunPart(cut, part.block).also { part.block.parts += it }
    }

    // the block ends where the segment that takes it past its length began, or for a lone segment, where its part did
    private fun capBlock() {
        val current = block!!
        val part = open!!
        val splitAt = if (segmentFrom > current.from) segmentFrom else part.from
        val end = if (segmentFrom > current.from) lastEnd!! else part.from
        val next = FunBlock(splitAt)
        val moving = current.parts.filter { it.from >= splitAt }
        current.parts.removeAll(moving.toSet())
        moving.forEach { it.block = next }
        next.parts += moving
        blocks += next
        closeBlock(current, end)
        block = next
    }

    private fun remember(prob: Float) {
        if (windows == ends.size) {
            ends = ends.copyOf(windows * 2)
            probs = probs.copyOf(windows * 2)
        }
        ends[windows] = at
        probs[windows] = prob
        windows++
    }

    private companion object {
        const val INITIAL = 1024
    }
}
