/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceBlocking
import org.fcitx.fcitx5.android.input.voice.VoiceLive
import org.fcitx.fcitx5.android.input.voice.VoiceMarks
import org.fcitx.fcitx5.android.input.voice.VoiceQuiet
import org.fcitx.fcitx5.android.input.voice.unseamed
import java.util.EnumSet
import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/** Ticks while speaking, or each part's text only once it ends; never back up within a talk once down. */
enum class Tier { STREAM, PART_BY_PART }

/** The status line's sentences, each told at most once a talk. */
enum class FunNotice {
    /** The phone is hot: each part's text comes once it ends. */
    HOT,

    /** Far behind: the end will be slow. */
    BEHIND,

    /** So far behind the microphone stopped. */
    STOPPED,
}

/**
 * One talk's numbers for `voice timing:`; [releaseMs] from the release to the last text, -1 if not released.
 * [wholesDropped]: blocks that took their parts' text; [wholesAborted]: whole blocks cut short by a tick due (seams too).
 * Seams ([FunConfig.seamPauseMs]), the talk's last block apart: [seamsMid] / [seamsLast] recognized with the end before
 * them, [seamDownsMid] / [seamDownsLast] that could have been and were not, in [seamMs] all told; [wholes] and [wholeMs]
 * are the blocks recognized alone; [wholesAtPartEnd] the blocks of one part that took its end's text as it was, counted in [partEnds].
 * Where the phone was told how fast to run ([FunRecognizer.pace]): [adpfTicks] ticks and [adpfFast] other calls, done so;
 * [tickTargetMs] the longest a tick was told it may take, [ticksLate] those told that took longer; [tickMaxMs] the
 * longest tick, told or not.
 */
class FunTiming(
    val tier: Tier,
    val ticks: Int,
    val partEnds: Int,
    val wholes: Int,
    val wholesDropped: Int,
    val wholesAborted: Int,
    val releaseMs: Long,
    val blocks: Int = 0,
    val audioMs: Long = 0,
    val tickMs: Long = 0,
    val partEndMs: Long = 0,
    val wholeMs: Long = 0,
    val intervalMinMs: Long = -1,
    val intervalMaxMs: Long = -1,
    val backlogMaxMs: Long = 0,
    val slowed: Boolean = false,
    val givenUp: Boolean = false,
    val seamsMid: Int = 0,
    val seamsLast: Int = 0,
    val seamDownsMid: Int = 0,
    val seamDownsLast: Int = 0,
    val seamMs: Long = 0,
    val wholesAtPartEnd: Int = 0,
    val adpfTicks: Int = 0,
    val adpfFast: Int = 0,
    val tickTargetMs: Long = 0,
    val ticksLate: Int = 0,
    val tickMaxMs: Long = 0,
) {
    /** The debug line, numbers only: nothing said is in it. */
    fun line() = "voice timing: engine=fun tier=${tier.name.lowercase()} audioMs=$audioMs releaseMs=$releaseMs " +
        "ticks=$ticks tickMs=$tickMs intervalMinMs=$intervalMinMs intervalMaxMs=$intervalMaxMs partEnds=$partEnds " +
        "partEndMs=$partEndMs blocks=$blocks wholes=$wholes wholeMs=$wholeMs wholesDropped=$wholesDropped " +
        "wholesAborted=$wholesAborted backlogMaxMs=$backlogMaxMs slowed=${if (slowed) 1 else 0} givenUp=${if (givenUp) 1 else 0} " +
        "seamsMid=$seamsMid seamsLast=$seamsLast seamDownsMid=$seamDownsMid seamDownsLast=$seamDownsLast seamMs=$seamMs " +
        "wholesAtPartEnd=$wholesAtPartEnd adpfTicks=$adpfTicks adpfFast=$adpfFast tickTargetMs=$tickTargetMs " +
        "ticksLate=$ticksLate tickMaxMs=$tickMaxMs"
}

/**
 * One talk recognized by Fun-ASR-Nano: the capture thread hands it audio and VAD odds ([heard]), the recognizer thread
 * calls [work] till it says the talk is done, and [out] gets text as `VoiceSegments` gives it ([Out.closed] a block's
 * final text, [Out.live] what is not closed yet), so `VoiceLive` takes it as it is.
 *
 * [FunCutter] cuts segments, parts and blocks. One job at a time, first found: a part's end (never dropped, in
 * order), then at the release the blocks [FunRelease] chose, else a tick due, else a whole block that fits before
 * the next tick is due, newest first. A tick due (on a hot phone, a part's end) aborts a whole block; one aborted twice
 * waits for the release. Aborts are made and cleared under one lock, so none is lost or lands on the next call. No tick
 * once the part's speech has paused: its end comes within [FunConfig.pauseMs]. Before the release, the end of a part
 * alone in its block, no seam ahead, is recognized as that block's whole is, and is its whole if the block ends so.
 *
 * A seam: a block closes typing up to its last clause and holds the rest while the next may begin within
 * [FunConfig.seamPauseMs]; that one is then recognized from the held block's start with what was typed of it as the
 * prefix, its text the held end rewritten and its own, if that fits where a whole block alone would (before the release,
 * on the block's first try only), else alone and joined to the held end, whose 。 the polish then writes as it reads
 * ([VoiceMarks.SEAM]). Typed text is never redone.
 */
@Suppress("LongParameterList") // each is a value the app passes in, the ime-core way
class FunTalk(
    private val recognizer: FunRecognizer,
    private val clock: () -> Long,
    private val config: FunConfig,
    calibration: FunCalibration.State,
    private val blocked: FunBlocked,
    private val quiet: VoiceQuiet,
    private val out: Out,
    /** The user's words to tell the recognizer of on a whole block, by the text heard of it (VoiceHomophones.promptWords). */
    private val hotwords: (String) -> List<String> = { emptyList() },
) {
    interface Out {
        fun live(text: String)
        /**
         * What a block types: up to its last clause while the next may take its end ([FunTalk]'s seam), [held] then:
         * what follows is said anew, so the mark ending [text] stays (VoiceLive.closed).
         */
        fun closed(text: String, held: Boolean)
        fun notice(n: FunNotice)
        fun timing(t: FunTiming)
    }

    private enum class Cut { TICK_DUE, PART_ENDED, RELEASE, GIVE_UP }

    // [pcm] holds the talk's samples from [base] on
    private sealed class Job(val pcm: FloatArray, val base: Long) {
        var cut: Cut? = null
        var startedAt = 0L
        // a tick's: what the phone may be told it may take; [paced] the phone was told how fast to run it
        var targetMs = 0L
        var paced = false

        class Tick(pcm: FloatArray, base: Long, val part: FunPart, val to: Long) : Job(pcm, base)
        /** [asWhole]: recognized as its block's whole would be, which it then is if the block holds this part alone. */
        class Final(pcm: FloatArray, base: Long, val part: FunPart, val asWhole: Boolean = false) : Job(pcm, base)
        /** [prefix] non-null: a seam, the audio from [from], the block before's start. [heard]: a second try's first text. */
        class Whole(
            pcm: FloatArray, base: Long, val block: FunBlock, val draft: String?, val banned: List<String>,
            val from: Long = block.from, val prefix: String? = null, val heard: String = "",
        ) : Job(pcm, base)
    }

    // a closed block's untyped end, for the next to be recognized with: [prefix] what is typed of the audio from [from]
    private class Held(val block: FunBlock, val tail: String, val prefix: String, val from: Long)

    // a second try at a blocked phrase: [text] the first's with it taken out
    private class Redo(val phrases: List<String>, val text: String, val seam: Boolean)

    private class Closing(val block: FunBlock, val raw: String, val clean: Boolean, val hold: Boolean)

    // what a whole block's run brought: its text clean of blocked phrases, or those to recognize again without;
    // [unprompted]: it reads as a word of the user's the run was not given
    private class Outcome(
        val result: FunResult?,
        val text: String = "",
        val redo: List<String> = emptyList(),
        val unprompted: Boolean = false,
    )

    private val cleaning = FunClean(blocked)
    private val lock = ReentrantLock()
    private val wake = lock.newCondition()
    private var changed = false
    // the samples from [base] on: what is typed already is dropped as the array grows. A running job keeps the array it
    // was given, so this one is never written over where a job may read
    private var audio = FloatArray(config.sampleRate * INITIAL_S)
    private var base = 0L
    private var count = 0L
    private val calibrating = FunCalibration(calibration, config.slowed)
    private val interval = FunInterval(config)
    private val finals = ArrayDeque<FunPart>()
    private val cutter = FunCutter(config, ::partEnded, ::adopt)
    private var tier = Tier.STREAM
    private var releasedAt = -1L
    private var cancelled = false
    private var done = false
    private var planned = false
    private var givenUp = false
    private var running: Job? = null
    private var lastFinalAt = 0L

    // the part whose ticks the recognizer keeps a prefix of, and the end of the tick it is of; recognizer thread only
    private var prefixOf: FunPart? = null
    private var prefixTo = 0L

    // blocks chosen at the release, those to take their parts' text, and the second try at a blocked phrase
    private val atRelease = HashSet<FunBlock>()
    private val fallback = HashSet<FunBlock>()
    private val redo = LinkedHashMap<FunBlock, Redo>()
    private val upgraded = HashSet<FunBlock>()

    // the last closed block's untyped end; [heldFrom] the audio kept for it, set as it closes, before its text is known
    private var held: Held? = null
    private var heldFrom: Long? = null

    private val notices = ArrayList<FunNotice>()
    private val told = EnumSet.noneOf(FunNotice::class.java)

    // recognizer thread only
    private var shown = ""
    private var liveRaw = ""
    private var liveClean = ""

    private var ticks = 0
    private var tickMs = 0L
    private var partEnds = 0
    private var partEndMs = 0L
    private var wholes = 0
    private var wholeMs = 0L
    private var wholesAborted = 0
    private var seamMs = 0L
    private var wholesAtPartEnd = 0
    // a block took its part end's text as the capture ended it: nothing else may show it till the next job
    private var adopted = false
    private var intervalMin = -1L
    private var intervalMax = -1L
    private var backlogMax = 0L
    private var slowed = false
    private var adpfTicks = 0
    private var adpfFast = 0
    private var tickTargetMax = 0L
    private var ticksLate = 0
    private var tickMax = 0L

    internal val blocks: List<FunBlock> get() = cutter.blocks

    internal val bufferedSamples: Int get() = lock.withLock { audio.size }

    /** On the capture thread, so cheap: [prob] is silero's for these samples. */
    fun heard(samples: FloatArray, prob: Float): Unit = lock.withLock {
        if (releasedAt >= 0 || cancelled) return
        fit(samples.size)
        samples.copyInto(audio, (count - base).toInt())
        count += samples.size
        cutter.window(samples.size, prob)
        val job = running
        if (job is Job.Whole && job.cut == null && tickDue()) cut(job, Cut.TICK_DUE)
        backlog()
        poke()
    }

    /** From any thread; only lowers the tier. */
    fun heat(tier: Tier) = lock.withLock {
        lower(tier)
        poke()
    }

    fun release() = lock.withLock {
        if (releasedAt < 0 && !cancelled) stop()
        poke()
    }

    /** Released: the capture's audio all in. */
    val released: Boolean get() = lock.withLock { releasedAt >= 0 }

    /** Nothing more is typed; a recognition under way is aborted. */
    fun cancel() = lock.withLock {
        cancelled = true
        recognizer.abort()
        poke()
    }

    /**
     * From any thread, the app's timer: past [FunConfig.giveUpMs] since the release or the last final text, gives up,
     * the call under way aborted; [work] then types what is final and ends. True if it gave up.
     */
    fun overdue(): Boolean = lock.withLock {
        val ending = releasedAt >= 0 && !done && !cancelled
        if (!ending || givenUp || clock() - lastFinalAt < config.giveUpMs) return false
        giveUp()
        running?.let { cut(it, Cut.GIVE_UP) }
        poke()
        true
    }

    /** On the recognizer thread, again till false: the talk is done. Waits while there is nothing to do. */
    fun work(): Boolean {
        while (true) {
            step()?.let { return it }
            lock.withLock {
                // bounded: a wake-up missed for any reason costs a second, not the thread every later talk queues on
                if (!changed) wake.await(WAIT_MS, TimeUnit.MILLISECONDS)
            }
        }
    }

    /** One job, or null when there is nothing to do till more is heard; false: the talk is done. */
    internal fun step(): Boolean? {
        tell()
        var idle = false
        var heldOut = false
        var pace = FunPace.NONE
        val job = lock.withLock {
            changed = false
            if (cancelled || done) return false
            if (releasedAt >= 0) {
                if (!planned) plan()
                if (clock() - lastFinalAt >= config.giveUpMs) giveUp()
            }
            val next = if (givenUp) null else next()
            if (next == null && releasedAt < 0) {
                idle = true
                // a held end whose pause ran out is typed as it is, a block that took its part end's text closes
                heldOut = held?.let { !holds(it.block) } == true || adopted
                adopted = false
            } else if (next == null) {
                done = true
            }
            running = next
            next?.also {
                // before the pace: the first one's sessions made (a few ms) count against the release's budget
                it.startedAt = clock()
                recognizer.resetAbort()
                pace = paceOf(it)
            }
        }
        if (job == null) {
            if (!idle) return finish()
            if (heldOut) show()
            return null
        }
        // outside the lock: the app's asks the system, which the capture thread must not wait for
        job.paced = recognizer.pace(pace, job.targetMs)
        val outcome = run(job)
        lock.withLock {
            running = null
            if (cancelled) return false
            apply(job, outcome)
        }
        show()
        return true
    }

    /** What this talk taught of the phone's speed, for the app to keep. */
    val calibrationAfter: FunCalibration.State
        get() = lock.withLock { calibrating.after }

    private fun poke() {
        changed = true
        wake.signalAll()
    }

    // under the lock, as step's resetAbort is: an abort meant for this job never reaches the next
    private fun cut(job: Job, why: Cut) {
        job.cut = why
        recognizer.abort()
    }

    // room for n more samples; when the array must grow, what is typed already is left behind
    private fun fit(n: Int) {
        val used = (count - base).toInt()
        if (used + n <= audio.size) return
        // speech starting now begins its part padMs early
        val pad = samples(config.padMs)
        val open = blocks.firstOrNull { !it.closed }?.from ?: count
        val keep = minOf(open, heldFrom ?: count, (cutter.speechFrom ?: count) - pad, count - pad)
            .coerceIn(base, count)
        val left = (count - keep).toInt()
        val next = FloatArray(if (left + n > audio.size / 2) maxOf(audio.size * 2, left + n) else audio.size)
        audio.copyInto(next, 0, (keep - base).toInt(), used)
        audio = next
        base = keep
    }

    private fun stop() {
        releasedAt = clock()
        lastFinalAt = releasedAt
        cutter.end()
        when (val job = running) {
            is Job.Tick -> cut(job, Cut.RELEASE)
            // one expected to end within the budget would only start again from nothing
            is Job.Whole -> if (job.startedAt + jobMs(job) - releasedAt > config.releaseBudgetMs) cut(job, Cut.RELEASE)
            else -> Unit
        }
    }

    private fun partEnded(part: FunPart) {
        if (part.to == part.from) {
            part.final = true
            return
        }
        finals.addLast(part)
        val job = running
        if (job is Job.Tick && job.part === part && job.cut == null) cut(job, Cut.PART_ENDED)
        // on a hot phone no tick bounds a whole block's time: a part's end does not wait behind it
        val partByPart = tier != Tier.STREAM && releasedAt < 0
        if (job is Job.Whole && job.cut == null && partByPart) cut(job, Cut.PART_ENDED)
    }

    private fun samples(ms: Long) = ms * config.sampleRate / 1000
    private fun ms(samples: Long) = samples * 1000 / config.sampleRate
    private fun seconds(samples: Long) = samples.toDouble() / config.sampleRate
    // a hot phone runs slower than it measured cool: a whole pass kept or started on the release's budget must still fit
    private fun wholeMs(b: FunBlock, from: Long = b.from) =
        calibrating.now.wholeMs(seconds(b.to - from)) * if (tier == Tier.STREAM) 1.0 else config.slowed

    private fun jobMs(job: Job.Whole) = wholeMs(job.block, job.from)

    private fun pausedFor(p: FunBlock, c: FunBlock) = c.from + samples(config.padMs) - p.to < samples(config.seamPauseMs)

    // the end of the block before [b] is held for it, near enough: [b] may be recognized with it
    private fun seamOf(b: FunBlock): Held? {
        val h = held ?: return null
        if (blocks.getOrNull(blocks.indexOf(b) - 1) !== h.block || !b.ended) return null
        return h.takeIf { pausedFor(h.block, b) && b.to - it.from <= samples(config.seamMaxMs) }
    }

    // where a seam of [b] ending at [to] would start, as the release plans before the block before may have closed
    private fun seamFrom(b: FunBlock, to: Long = b.to): Long? {
        val i = blocks.indexOf(b)
        if (i < 1 || !pausedFor(blocks[i - 1], b)) return null
        val from = held?.takeIf { it.block === blocks[i - 1] }?.from ?: blocks[i - 1].from
        return from.takeIf { to - it <= samples(config.seamMaxMs) }
    }

    // the same audio as the block's whole (a part starts where its block does): one call where there were two, 1.2 s apart
    private fun asWhole(part: FunPart): Boolean {
        val b = part.block
        return config.wholeAtPartEnd && releasedAt < 0 && b.parts.singleOrNull() === part && part.from == b.from && seamFrom(b, part.to) == null
    }

    // a block ended (or its one part's end recognized as its whole): that text is its whole if the part is all of it
    private fun adopt(b: FunBlock) {
        if (!b.ended || b.whole != null || b in redo) return
        val part = b.parts.singleOrNull()?.takeIf { it.from == b.from && it.to == b.to } ?: return
        val text = part.whole ?: return
        adopted = true
        // the block's own whole would read the blocked phrase again: tried again without it straight away
        if (part.blocked.isEmpty()) {
            b.whole = text
            wholesAtPartEnd++
        } else {
            redo[b] = Redo(part.blocked, text, false)
        }
    }

    private fun seamJob(b: FunBlock, h: Held, banned: List<String>, heard: String = ""): Job.Whole {
        // as a whole block's: what showed of it, the held end without its mark first
        val tail = h.tail.trimEnd { it in VoiceMarks.JOINING }.unseamed()
        val draft = if (banned.isEmpty()) VoiceLive.join(tail, joined(b.parts.map { it.text })).ifBlank { null } else null
        return Job.Whole(audio, base, b, draft, banned, h.from, h.prefix.unseamed(), heard)
    }

    // the block before [b] may yet hold its end for it: [b] began, or speech may begin, within the seam's pause
    private fun holds(b: FunBlock): Boolean {
        blocks.getOrNull(blocks.indexOf(b) + 1)?.let { return pausedFor(b, it) }
        if (releasedAt >= 0 || cancelled) return false
        return (cutter.speechFrom ?: count) - b.to < samples(config.seamPauseMs)
    }

    // after the release: started now, it would end within the budget
    private fun fits(cost: Double) = clock() - releasedAt + cost <= config.releaseBudgetMs

    private fun intervalMs(part: FunPart) = interval.ms(clock(), calibrating.now.tickMs(seconds(count - part.from)))

    private fun tickDue(): Boolean {
        val part = cutter.open ?: return false
        return tier == Tier.STREAM && finals.isEmpty() && !cutter.paused && count - part.lastTickAt >= samples(intervalMs(part))
    }

    private fun next(): Job? {
        finals.firstOrNull()?.let { return Job.Final(audio, base, it, asWhole(it)) }
        redone()?.let { return it }
        if (releasedAt >= 0) return releaseNext()
        val part = cutter.open
        if (part != null && tickDue()) {
            val every = intervalMs(part)
            intervalMin = if (intervalMin < 0) every else minOf(intervalMin, every)
            intervalMax = maxOf(intervalMax, every)
            part.lastTickAt = count
            val tickMs = calibrating.now.tickMs(seconds(count - part.from))
            return Job.Tick(audio, base, part, count).also { it.targetMs = interval.tickTargetMs(clock(), every, tickMs) }
        }
        val room = room()
        for (b in blocks.asReversed()) {
            if (!waiting(b)) continue
            // with the end before it if that fits too, else alone: never put off for the seam, nor tried twice, as its
            // longer run is the likelier to be cut short by a tick
            seamOf(b)?.takeIf { b.aborts == 0 }?.let { if (wholeMs(b, it.from) <= room) return seamJob(b, it, emptyList()) }
            if (wholeMs(b) <= room) return Job.Whole(audio, base, b, draft(b), emptyList())
        }
        return null
    }

    // a hot phone's as they are: its tier already holds the work back
    private fun paceOf(job: Job) =
        if (tier != Tier.STREAM) FunPace.NONE else if (job is Job.Tick) FunPace.DRAFT else FunPace.FAST

    private fun waiting(b: FunBlock) = b.ended && b.whole == null && b !in redo && b.aborts < MAX_ABORTS

    private fun releaseNext(): Job? {
        while (true) {
            val block = blocks.firstOrNull { it in atRelease && it.whole == null } ?: return null
            if (block in upgraded) seamOf(block)?.let { if (fits(wholeMs(block, it.from))) return seamJob(block, it, emptyList()) }
            if (fits(wholeMs(block))) return Job.Whole(audio, base, block, draft(block), emptyList())
            toParts(block)
            // its parts' ends come first
            finals.firstOrNull()?.let { return Job.Final(audio, base, it) }
        }
    }

    // a second try at a blocked phrase, as a whole block's first: before the release only if it fits before the next
    // tick, after it only within the budget, else its first try's text with the phrase taken out
    private fun redone(): Job? {
        for ((b, entry) in redo.entries.toList()) {
            // a seam's again as a seam: its first text holds the end before
            val job = (if (entry.seam) seamOf(b) else null)?.let { seamJob(b, it, entry.phrases, entry.text) }
                ?: Job.Whole(audio, base, b, null, entry.phrases, heard = entry.text)
            val cost = jobMs(job)
            if (releasedAt < 0) {
                if (b.aborts < MAX_ABORTS && cost <= room()) return job
            } else if (fits(cost)) {
                return job
            } else {
                b.whole = entry.text
                b.seamed = entry.seam
                redo.remove(b)
            }
        }
        return null
    }

    // past the budget after all: the block takes its parts' text, their ends recognized again as before the release
    private fun toParts(b: FunBlock) {
        atRelease -= b
        fallback += b
        val all = (finals + b.parts.filter { it.ended && !it.final && it.to > it.from }).sortedBy { it.from }
        finals.clear()
        finals.addAll(all)
    }

    // ms till the next tick may be due: in a pause, speech starting now would have its first after an interval
    private fun room(): Double {
        if (tier != Tier.STREAM) return Double.POSITIVE_INFINITY
        cutter.open?.let { return ms(it.lastTickAt + samples(intervalMs(it)) - count).toDouble() }
        val from = cutter.speechFrom ?: count
        val first = interval.ms(clock(), calibrating.now.tickMs(config.tickMs / MS_PER_S))
        return ms(from - samples(config.padMs) + samples(first) - count).toDouble()
    }

    private fun draft(block: FunBlock) = joined(block.parts.map { it.text }).ifBlank { null }

    private fun joined(texts: List<String>) = texts.fold("") { all, t -> VoiceLive.join(all, t) }

    // where in the job's array, and how many: the recognizer refuses past a minute, which a block never reaches
    private fun Job.at(from: Long) = (from - base).toInt()
    private fun span(from: Long, to: Long) = (to - from).also { check(it <= MAX_SAMPLES) { "$it samples" } }.toInt()

    private fun run(job: Job): Outcome = when (job) {
        is Job.Tick -> {
            startPart(job.part)
            val result = recognizer.tick(job.pcm, job.at(job.part.from), span(job.part.from, job.to), false)
            if (result != null) prefixTo = job.to
            Outcome(result)
        }
        is Job.Final -> if (job.asWhole) {
            val part = job.part
            val draft = part.text.ifBlank { null }
            val words = hotwords(draft ?: "")
            val result = recognizer.whole(job.pcm, job.at(part.from), span(part.from, part.to), draft, emptyList(), words)
            // the prefix the part's ticks kept is of no use to the next part
            if (result != null) {
                recognizer.partEnd()
                prefixOf = null
            }
            // the last tick misses what came after it, a short part has none: the block's whole is given the words then
            val outcome = judged(result, emptyList())
            if (result != null && hotwords(outcome.text).any { it !in words }) {
                Outcome(result, outcome.text, outcome.redo, unprompted = true)
            } else {
                outcome
            }
        } else {
            val part = job.part
            // a soft cut looks back up to 3 s: a tick past it holds the next part's words; past a pause's start only quiet
            if (part.cutInSpeech && prefixTo > part.to) prefixOf = null
            startPart(part)
            val result = recognizer.tick(job.pcm, job.at(part.from), span(part.from, part.to), true)
            if (result != null) {
                recognizer.partEnd()
                prefixOf = null
            }
            Outcome(result)
        }
        is Job.Whole -> {
            val b = job.block
            // a second try has no draft: its first try's text is what was heard (in the job: giveUp clears redo meanwhile)
            val heard = job.draft ?: job.heard
            val words = hotwords(heard)
            val n = span(job.from, b.to)
            val result = if (job.prefix != null) {
                recognizer.seam(job.pcm, job.at(job.from), n, job.prefix, job.draft, job.banned, words)
            } else {
                recognizer.whole(job.pcm, job.at(b.from), n, job.draft, job.banned, words)
            }
            judged(result, job.banned)
        }
    }

    // a whole block's text clean of blocked phrases, or those to recognize again without
    private fun judged(result: FunResult?, banned: List<String>): Outcome = when {
        result == null -> Outcome(null)
        banned.isNotEmpty() -> Outcome(result, cleaning.clean(result.text))
        else -> when (val fix = blocked.fix(result.text)) {
            is Fix.Clean -> Outcome(result, fix.text)
            is Fix.Redecode -> Outcome(result, cleaning.clean(VoiceBlocking.deleted(fix.text, fix.phrases)), fix.phrases)
        }
    }

    // another part's tick must not start from the prefix the recognizer keeps
    private fun startPart(part: FunPart) {
        if (prefixOf === part) return
        recognizer.partEnd()
        prefixOf = part
        prefixTo = part.from
    }

    private fun apply(job: Job, outcome: Outcome) {
        val result = outcome.result
        val hot = tier != Tier.STREAM
        if (result != null && job.paced && job !is Job.Tick) adpfFast++
        when (job) {
            is Job.Tick -> if (result != null) {
                ticks++
                tickMs += result.ms
                tickMax = maxOf(tickMax, result.ms)
                job.part.ticks++
                // done as its part was cut before where it got to: the part's end says what is in it
                if (!job.part.final && !(job.part.ended && job.to > job.part.to)) job.part.text = result.text
                if (job.paced) {
                    adpfTicks++
                    tickTargetMax = maxOf(tickTargetMax, job.targetMs)
                    if (result.ms > job.targetMs) ticksLate++
                }
                learnt(calibrating.tick(seconds(job.to - job.part.from), result.ms, hot, if (job.paced) job.targetMs else 0))
            }
            is Job.Final -> if (result != null) {
                val part = job.part
                finals.remove(part)
                part.text = result.text
                part.final = true
                partEnds++
                partEndMs += result.ms
                interval.partEnd(clock(), result.ms)
                val s = seconds(part.to - part.from)
                // a whole's run on a tick's draft or none decodes longer than the whole line's, drafted by part ends
                if (!job.asWhole) learnt(calibrating.tick(s, result.ms, hot))
                lastFinalAt = clock()
                // a second try without a blocked phrase is given the words its first's text reads as anyway
                if (job.asWhole && (!outcome.unprompted || outcome.redo.isNotEmpty())) {
                    part.whole = outcome.text
                    part.blocked = outcome.redo
                    adopt(part.block)
                }
            }
            is Job.Whole -> applyWhole(job, outcome, hot)
        }
    }

    private fun applyWhole(job: Job.Whole, outcome: Outcome, hot: Boolean) {
        val b = job.block
        val result = outcome.result
        if (result == null) {
            // a second try cut short stays one: tried again, else its first's text as redone() decides
            if (job.cut == Cut.TICK_DUE || job.cut == Cut.PART_ENDED) {
                b.aborts++
                wholesAborted++
            }
            return
        }
        val seam = job.prefix != null
        if (seam) seamMs += result.ms else wholes++
        if (!seam) wholeMs += result.ms
        // a seam's prefix is read, not written, so it runs cheaper a second than a whole block's line: neither learnt
        // from nor judged against it, where reading as fast would break a streak of slow ones
        if (!seam) learnt(calibrating.whole(seconds(b.to - job.from), result.ms, hot))
        lastFinalAt = clock()
        redo.remove(b)
        if (outcome.redo.isNotEmpty() && (releasedAt < 0 || fits(jobMs(job)))) {
            redo[b] = Redo(outcome.redo, outcome.text, seam)
        } else {
            b.whole = outcome.text
            b.seamed = seam
        }
    }

    private fun learnt(slow: Boolean) {
        if (!slow) return
        slowed = true
        lower(Tier.PART_BY_PART)
    }

    private fun lower(to: Tier) {
        if (to <= tier) return
        tier = to
        notify(FunNotice.HOT)
    }

    private fun notify(n: FunNotice) {
        if (told.add(n)) notices += n
    }

    private fun backlog() {
        val behind = ms(finals.sumOf { it.to - it.from })
        backlogMax = maxOf(backlogMax, behind)
        if (behind > config.behindMs) notify(FunNotice.BEHIND)
        if (behind > config.stopMs) {
            notify(FunNotice.STOPPED)
            stop()
        }
    }

    private fun plan() {
        planned = true
        val pending = blocks.filter { it.whole == null && it !in redo }
        // less what a whole block kept running past the release took
        val costs = pending.map { wholeMs(it) }
        val budget = config.releaseBudgetMs - (clock() - releasedAt)
        val chosen = FunRelease.plan(costs, pending.lastOrNull() === blocks.lastOrNull(), budget)
        val seams = FunRelease.seams(costs, pending.map { b -> seamFrom(b)?.let { wholeMs(b, it) } }, chosen, budget)
        pending.forEachIndexed { i, b -> if (seams[i]) upgraded += b }
        pending.forEachIndexed { i, b ->
            if (chosen[i]) {
                atRelease += b
                finals.removeAll { it.block === b }
            } else {
                fallback += b
            }
        }
    }

    // what is final is typed, a second try's first text too; the rest is lost
    private fun giveUp() {
        givenUp = true
        for ((b, entry) in redo) {
            b.whole = entry.text
            b.seamed = entry.seam
        }
        for (b in blocks) if (b.whole == null) fallback += b
        redo.clear()
        finals.clear()
    }

    private fun resolved(b: FunBlock) = b.ended && (b.whole != null || (b in fallback && (givenUp || b.parts.all { it.final })))

    private fun finish(): Boolean {
        show()
        val timing = lock.withLock {
            val last = blocks.lastOrNull()
            val mid = blocks.filter { it !== last }
            FunTiming(
                tier, ticks, partEnds, wholes, fallback.size, wholesAborted, clock() - releasedAt,
                blocks.size, ms(count), tickMs, partEndMs, wholeMs, intervalMin, intervalMax, backlogMax, slowed, givenUp,
                mid.count { it.seamed }, if (last?.seamed == true) 1 else 0, mid.count { it.seamable && !it.seamed },
                if (last != null && last.seamable && !last.seamed) 1 else 0, seamMs, wholesAtPartEnd,
                adpfTicks, adpfFast, tickTargetMax, ticksLate, tickMax,
            )
        }
        tell()
        out.timing(timing)
        return false
    }

    /** From any thread, each notice once: the capture's too after [heard], so 已停止收音 is not held behind a running call. */
    fun tell() {
        val now = lock.withLock { notices.toList().also { notices.clear() } }
        now.forEach { out.notice(it) }
    }

    /**
     * Blocks resolved are closed in order; what is not closed shows. One the next may be recognized with ([holds]) types
     * up to its last clause and holds the rest, which the next takes: rewritten by a seam, else joined to its text.
     */
    private fun show() {
        val closing = ArrayList<Closing>()
        var outOfTime: Held? = null
        var chain: Held?
        val open: List<Triple<String, Long, Long>>
        lock.withLock {
            held?.let { if (!holds(it.block)) outOfTime = it }
            if (outOfTime != null) held = null
            for (b in blocks.dropWhile { it.closed }) {
                if (!resolved(b)) break
                b.closed = true
                val whole = b.whole
                closing += Closing(b, whole ?: joined(b.parts.filter { it.final }.map { it.text }), whole != null, holds(b))
            }
            chain = held
            // the audio a seam would need, kept from now: the closings' texts are not known till below
            if (closing.any { it.hold }) heldFrom = minOf(chain?.from ?: Long.MAX_VALUE, closing.first().block.from)
            open = blocks.filter { !it.closed }.map { b ->
                Triple(b.whole ?: joined(b.parts.map { it.text }), b.from, if (b.ended) b.to else count)
            }
        }
        // each block judged alone, as close() judges it: a voiced one beside shows no noise's text, to take it back after
        val live = joined(open.filter { (text, from, to) -> quiet.keeps(cleaning.clean(text), from, to) }.map { it.first })
        tell()
        outOfTime?.let { closed(it.tail) }
        if (closing.isNotEmpty()) {
            for (c in closing) chain = close(c, chain)
            lock.withLock {
                held = chain
                heldFrom = chain?.from
            }
        } else if (outOfTime != null) {
            lock.withLock { heldFrom = null }
        }
        live(chain?.let { VoiceLive.join(it.tail, live) } ?: live)
    }

    // what is not typed, the held end first (judged at its close)
    private fun live(all: String) {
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

    private fun closed(text: String, held: Boolean = false) {
        if (text.isNotEmpty() || shown.isNotEmpty()) out.closed(text, held)
        shown = ""
    }

    // [c] typed, with [before]'s end, the block before's held for it if any; what it holds in turn
    private fun close(c: Closing, before: Held?): Held? {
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
            before == null -> Held(b, tail, head, b.from)
            !b.seamed && ownFrom in 0..end -> Held(b, tail, text.substring(ownFrom, end), b.from)
            else -> Held(b, tail, VoiceLive.join(before.prefix, head), before.from)
        }
    }

    // up to its last clause; after a join no seam of the next can reach back past, the held end is final and typed too
    private fun typedEnd(b: FunBlock, before: Held?, text: String, ownFrom: Int): Int {
        val settled = VoiceLive.settledEnd(text.trimEnd { it in VoiceMarks.JOINING || it.isWhitespace() })
        val alone = before != null && !b.seamed && ownFrom >= 0 && b.to - before.from > samples(config.seamMaxMs)
        return if (alone) maxOf(settled, ownFrom) else settled
    }

    private companion object {
        const val INITIAL_S = 10
        const val MAX_ABORTS = 2
        const val MS_PER_S = 1000.0
        const val WAIT_MS = 1000L

        // fa.h's FA_MAX_SAMPLES
        const val MAX_SAMPLES = 960_000L
    }
}
