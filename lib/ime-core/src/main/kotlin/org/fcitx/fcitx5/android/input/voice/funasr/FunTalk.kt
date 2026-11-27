/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceBlocking
import org.fcitx.fcitx5.android.input.voice.VoiceLive
import org.fcitx.fcitx5.android.input.voice.VoiceQuiet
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
 * [wholesDropped]: blocks that took their parts' text; [wholesAborted]: whole blocks cut short by a tick due.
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
) {
    /** The debug line, numbers only: nothing said is in it. */
    fun line() = "voice timing: engine=fun tier=${tier.name.lowercase()} audioMs=$audioMs releaseMs=$releaseMs " +
        "ticks=$ticks tickMs=$tickMs intervalMinMs=$intervalMinMs intervalMaxMs=$intervalMaxMs partEnds=$partEnds " +
        "partEndMs=$partEndMs blocks=$blocks wholes=$wholes wholeMs=$wholeMs wholesDropped=$wholesDropped " +
        "wholesAborted=$wholesAborted backlogMaxMs=$backlogMaxMs slowed=${if (slowed) 1 else 0} givenUp=${if (givenUp) 1 else 0}"
}

/**
 * One talk recognized by Fun-ASR-Nano: the capture thread hands it audio and VAD odds ([heard]), the recognizer thread
 * calls [work] till it says the talk is done, and [out] gets text as `VoiceSegments` gives it ([Out.closed] a block's
 * final text, [Out.live] what is not closed yet), so `VoiceLive` takes it as it is.
 *
 * [FunCutter] cuts segments, parts and blocks. One job at a time, first found: a part's end (never dropped, in
 * order), then at the release the blocks [FunRelease] chose, else a tick due, else a whole block that fits before
 * the next tick is due, newest first. A tick due (on a hot phone, a part's end) aborts a whole block; one aborted twice
 * waits for the release. Aborts are made and cleared under one lock, so none is lost or lands on the next call.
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
        fun closed(text: String)
        fun notice(n: FunNotice)
        fun timing(t: FunTiming)
    }

    private enum class Cut { TICK_DUE, PART_ENDED, RELEASE, GIVE_UP }

    // [pcm] holds the talk's samples from [base] on
    private sealed class Job(val pcm: FloatArray, val base: Long) {
        var cut: Cut? = null
        var startedAt = 0L

        class Tick(pcm: FloatArray, base: Long, val part: FunPart, val to: Long) : Job(pcm, base)
        class Final(pcm: FloatArray, base: Long, val part: FunPart) : Job(pcm, base)
        class Whole(pcm: FloatArray, base: Long, val block: FunBlock, val draft: String?, val banned: List<String>) : Job(pcm, base)
    }

    // what a whole block's run brought: its text clean of blocked phrases, or those to recognize again without
    private class Outcome(val result: FunResult?, val text: String = "", val redo: List<String> = emptyList())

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
    private val cutter = FunCutter(config, ::partEnded) {}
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
    private val redo = LinkedHashMap<FunBlock, Pair<List<String>, String>>()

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
    private var intervalMin = -1L
    private var intervalMax = -1L
    private var backlogMax = 0L
    private var slowed = false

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
        val job = lock.withLock {
            changed = false
            if (cancelled || done) return false
            if (releasedAt >= 0) {
                if (!planned) plan()
                if (clock() - lastFinalAt >= config.giveUpMs) giveUp()
            }
            val next = if (givenUp) null else next()
            if (next == null) {
                if (releasedAt < 0) return null
                done = true
            }
            running = next
            next?.also {
                it.startedAt = clock()
                recognizer.resetAbort()
            }
        } ?: return finish()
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
        val keep = minOf(blocks.firstOrNull { !it.closed }?.from ?: count, (cutter.speechFrom ?: count) - pad, count - pad)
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
            is Job.Whole -> if (job.startedAt + wholeMs(job.block) - releasedAt > config.releaseBudgetMs) cut(job, Cut.RELEASE)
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
    private fun wholeMs(b: FunBlock) = calibrating.now.wholeMs(seconds(b.to - b.from)) * if (tier == Tier.STREAM) 1.0 else config.slowed

    // after the release: started now, it would end within the budget
    private fun fits(cost: Double) = clock() - releasedAt + cost <= config.releaseBudgetMs

    private fun intervalMs(part: FunPart) = interval.ms(clock(), calibrating.now.tickMs(seconds(count - part.from)))

    private fun tickDue(): Boolean {
        val part = cutter.open ?: return false
        return tier == Tier.STREAM && finals.isEmpty() && count - part.lastTickAt >= samples(intervalMs(part))
    }

    private fun next(): Job? {
        finals.firstOrNull()?.let { return Job.Final(audio, base, it) }
        redone()?.let { return it }
        if (releasedAt >= 0) {
            while (true) {
                val block = blocks.firstOrNull { it in atRelease && it.whole == null } ?: return null
                if (fits(wholeMs(block))) return Job.Whole(audio, base, block, draft(block), emptyList())
                toParts(block)
                // its parts' ends come first
                finals.firstOrNull()?.let { return Job.Final(audio, base, it) }
            }
        }
        val part = cutter.open
        if (part != null && tickDue()) {
            val every = intervalMs(part)
            intervalMin = if (intervalMin < 0) every else minOf(intervalMin, every)
            intervalMax = maxOf(intervalMax, every)
            part.lastTickAt = count
            return Job.Tick(audio, base, part, count)
        }
        val room = room()
        val block = blocks.asReversed().firstOrNull {
            it.ended && it.whole == null && it !in redo && it.aborts < MAX_ABORTS && wholeMs(it) <= room
        } ?: return null
        return Job.Whole(audio, base, block, draft(block), emptyList())
    }

    // a second try at a blocked phrase, as a whole block's first: before the release only if it fits before the next
    // tick, after it only within the budget, else its first try's text with the phrase taken out
    private fun redone(): Job? {
        for ((b, entry) in redo.entries.toList()) {
            val cost = wholeMs(b)
            if (releasedAt < 0) {
                if (b.aborts < MAX_ABORTS && cost <= room()) return Job.Whole(audio, base, b, null, entry.first)
            } else if (fits(cost)) {
                return Job.Whole(audio, base, b, null, entry.first)
            } else {
                b.whole = entry.second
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
        is Job.Final -> {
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
            // a second try has no draft: its first try's text is what was heard
            val heard = job.draft ?: redo[b]?.second.orEmpty()
            val result = recognizer.whole(job.pcm, job.at(b.from), span(b.from, b.to), job.draft, job.banned, hotwords(heard))
            when {
                result == null -> Outcome(null)
                job.banned.isNotEmpty() -> Outcome(result, clean(result.text))
                else -> when (val fix = blocked.fix(result.text)) {
                    is Fix.Clean -> Outcome(result, fix.text)
                    is Fix.Redecode -> Outcome(result, clean(VoiceBlocking.deleted(fix.text, fix.phrases)), fix.phrases)
                }
            }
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
        when (job) {
            is Job.Tick -> if (result != null) {
                ticks++
                tickMs += result.ms
                job.part.ticks++
                // done as its part was cut before where it got to: the part's end says what is in it
                if (!job.part.final && !(job.part.ended && job.to > job.part.to)) job.part.text = result.text
                learnt(calibrating.tick(seconds(job.to - job.part.from), result.ms, hot))
            }
            is Job.Final -> if (result != null) {
                val part = job.part
                finals.remove(part)
                part.text = result.text
                part.final = true
                partEnds++
                partEndMs += result.ms
                interval.partEnd(clock(), result.ms)
                learnt(calibrating.tick(seconds(part.to - part.from), result.ms, hot))
                lastFinalAt = clock()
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
        wholes++
        wholeMs += result.ms
        learnt(calibrating.whole(seconds(b.to - b.from), result.ms, hot))
        lastFinalAt = clock()
        redo.remove(b)
        if (outcome.redo.isNotEmpty() && (releasedAt < 0 || fits(wholeMs(b)))) redo[b] = outcome.redo to outcome.text else b.whole = outcome.text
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
        val chosen = FunRelease.plan(
            pending.map { wholeMs(it) },
            pending.lastOrNull() === blocks.lastOrNull(),
            config.releaseBudgetMs - (clock() - releasedAt),
        )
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
        for ((b, entry) in redo) b.whole = entry.second
        for (b in blocks) if (b.whole == null) fallback += b
        redo.clear()
        finals.clear()
    }

    private fun resolved(b: FunBlock) = b.ended && (b.whole != null || (b in fallback && (givenUp || b.parts.all { it.final })))

    private fun finish(): Boolean {
        show()
        val timing = lock.withLock {
            FunTiming(
                tier, ticks, partEnds, wholes, fallback.size, wholesAborted, clock() - releasedAt,
                blocks.size, ms(count), tickMs, partEndMs, wholeMs, intervalMin, intervalMax, backlogMax, slowed, givenUp,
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

    /** Blocks resolved are closed in order; what is not closed shows. */
    private fun show() {
        val closing = ArrayList<Triple<FunBlock, String, Boolean>>()
        val live: String
        val liveFrom: Long
        val to: Long
        lock.withLock {
            for (b in blocks.dropWhile { it.closed }) {
                if (!resolved(b)) break
                b.closed = true
                val whole = b.whole
                closing += Triple(b, whole ?: joined(b.parts.filter { it.final }.map { it.text }), whole != null)
            }
            val open = blocks.filter { !it.closed }
            live = joined(open.map { b -> b.whole ?: joined(b.parts.map { it.text }) })
            liveFrom = open.firstOrNull()?.from ?: count
            to = count
        }
        tell()
        for ((b, raw, clean) in closing) {
            val text = (if (clean) raw else clean(raw)).let { if (quiet.keeps(it, b.from, b.to)) it else "" }
            if (text.isNotEmpty() || shown.isNotEmpty()) out.closed(text)
            shown = ""
        }
        if (live != liveRaw) {
            liveRaw = live
            liveClean = clean(live)
        }
        val text = liveClean.let { if (quiet.keeps(it, liveFrom, to)) it else "" }
        if (text != shown) {
            shown = text
            out.live(text)
        }
    }

    // what is never typed: a blocked phrase written another way, else taken out
    private fun clean(text: String): String {
        var t = text
        repeat(CLEAN_TRIES) {
            when (val fix = blocked.fix(t)) {
                is Fix.Clean -> return fix.text
                is Fix.Redecode -> t = VoiceBlocking.deleted(fix.text, fix.phrases)
            }
        }
        // what is left with the phrases found taken out, rather than the block lost
        return t
    }

    private companion object {
        const val INITIAL_S = 10
        const val MAX_ABORTS = 2
        const val CLEAN_TRIES = 3
        const val MS_PER_S = 1000.0
        const val WAIT_MS = 1000L

        // fa.h's FA_MAX_SAMPLES
        const val MAX_SAMPLES = 960_000L
    }
}
