/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceBlocking
import org.fcitx.fcitx5.android.input.voice.VoiceQuiet
import java.util.EnumSet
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
 * the next tick is due, newest first. A tick due aborts a whole block; one aborted twice waits for the release.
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
) {
    interface Out {
        fun live(text: String)
        fun closed(text: String)
        fun notice(n: FunNotice)
        fun timing(t: FunTiming)
    }

    private enum class Cut { TICK_DUE, PART_ENDED, RELEASE, GIVE_UP }

    private sealed class Job(val pcm: FloatArray) {
        var cut: Cut? = null

        class Tick(pcm: FloatArray, val part: FunPart, val to: Long) : Job(pcm)
        class Final(pcm: FloatArray, val part: FunPart) : Job(pcm)
        class Whole(pcm: FloatArray, val block: FunBlock, val draft: String?, val banned: List<String>) : Job(pcm)
    }

    // what a whole block's run brought: its text clean of blocked phrases, or those to recognize again without
    private class Outcome(val result: FunResult?, val text: String = "", val redo: List<String> = emptyList())

    private val lock = ReentrantLock()
    private val wake = lock.newCondition()
    private var changed = false
    private var audio = FloatArray(config.sampleRate * INITIAL_S)
    private var count = 0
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
    private var abortNow = false
    private var lastFinalAt = 0L

    // the part whose ticks the recognizer keeps a prefix of; another's tick must not start from it
    private var prefixOf: FunPart? = null

    // blocks chosen at the release, those to take their parts' text, and the second try at a blocked phrase
    private val atRelease = HashSet<FunBlock>()
    private val fallback = HashSet<FunBlock>()
    private val redo = HashMap<FunBlock, Pair<List<String>, String>>()

    private val notices = ArrayList<FunNotice>()
    private val told = EnumSet.noneOf(FunNotice::class.java)

    // recognizer thread only
    private var shown = ""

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

    /** On the capture thread, so cheap: [prob] is silero's for these samples. */
    fun heard(samples: FloatArray, prob: Float) {
        val abort = lock.withLock {
            if (releasedAt >= 0 || cancelled) return
            if (count + samples.size > audio.size) audio = audio.copyOf(maxOf(audio.size * 2, count + samples.size))
            samples.copyInto(audio, count)
            count += samples.size
            cutter.window(samples.size, prob)
            val job = running
            if (job is Job.Whole && job.cut == null && tickDue()) cut(job, Cut.TICK_DUE)
            backlog()
            poke()
            takeAbort()
        }
        if (abort) recognizer.abort()
    }

    /** From any thread; only lowers the tier. */
    fun heat(tier: Tier) = lock.withLock {
        lower(tier)
        poke()
    }

    fun release() {
        val abort = lock.withLock {
            if (releasedAt < 0 && !cancelled) stop()
            poke()
            takeAbort()
        }
        if (abort) recognizer.abort()
    }

    /** Nothing more is typed; a recognition under way is aborted. */
    fun cancel() {
        lock.withLock {
            cancelled = true
            poke()
        }
        recognizer.abort()
    }

    /**
     * From any thread, the app's timer: past [FunConfig.giveUpMs] since the release or the last final text, gives up,
     * the call under way aborted; [work] then types what is final and ends. True if it gave up.
     */
    fun overdue(): Boolean {
        val abort = lock.withLock {
            val ending = releasedAt >= 0 && !done && !cancelled
            if (!ending || givenUp || clock() - lastFinalAt < config.giveUpMs) return false
            giveUp()
            running?.let { cut(it, Cut.GIVE_UP) }
            poke()
            takeAbort()
        }
        if (abort) recognizer.abort()
        return true
    }

    /** On the recognizer thread, again till false: the talk is done. Waits while there is nothing to do. */
    fun work(): Boolean {
        while (true) {
            step()?.let { return it }
            lock.withLock {
                while (!changed) wake.await()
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
            next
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

    // whether the caller should abort the recognizer, once out of the lock
    private fun cut(job: Job, why: Cut) {
        job.cut = why
        abortNow = true
    }

    private fun takeAbort() = abortNow.also { abortNow = false }

    private fun stop() {
        releasedAt = clock()
        lastFinalAt = releasedAt
        cutter.end()
        val job = running
        if (job is Job.Tick || job is Job.Whole) cut(job!!, Cut.RELEASE)
    }

    private fun partEnded(part: FunPart) {
        if (part.to == part.from) {
            part.final = true
            return
        }
        finals.addLast(part)
        val job = running
        if (job is Job.Tick && job.part === part && job.cut == null) cut(job, Cut.PART_ENDED)
    }

    private fun samples(ms: Long) = ms * config.sampleRate / 1000
    private fun ms(samples: Long) = samples * 1000 / config.sampleRate
    private fun seconds(samples: Long) = samples.toDouble() / config.sampleRate

    private fun intervalMs(part: FunPart) = interval.ms(clock(), calibrating.now.tickMs(seconds(count - part.from)))

    private fun tickDue(): Boolean {
        val part = cutter.open ?: return false
        return tier == Tier.STREAM && finals.isEmpty() && count - part.lastTickAt >= samples(intervalMs(part))
    }

    private fun next(): Job? {
        finals.firstOrNull()?.let { return Job.Final(audio, it) }
        redo.keys.firstOrNull()?.let { return Job.Whole(audio, it, null, redo.getValue(it).first) }
        if (releasedAt >= 0) {
            val block = blocks.firstOrNull { it in atRelease && it.whole == null } ?: return null
            return Job.Whole(audio, block, draft(block), emptyList())
        }
        val part = cutter.open
        if (part != null && tickDue()) {
            val every = intervalMs(part)
            intervalMin = if (intervalMin < 0) every else minOf(intervalMin, every)
            intervalMax = maxOf(intervalMax, every)
            part.lastTickAt = count.toLong()
            return Job.Tick(audio, part, count.toLong())
        }
        val room = room()
        val block = blocks.asReversed().firstOrNull {
            it.ended && it.whole == null && it.aborts < MAX_ABORTS && calibrating.now.wholeMs(seconds(it.to - it.from)) <= room
        } ?: return null
        return Job.Whole(audio, block, draft(block), emptyList())
    }

    // ms till the next tick may be due: in a pause, speech starting now would have its first after an interval
    private fun room(): Double {
        if (tier != Tier.STREAM) return Double.POSITIVE_INFINITY
        cutter.open?.let { return ms(it.lastTickAt + samples(intervalMs(it)) - count).toDouble() }
        val from = cutter.speechFrom ?: count.toLong()
        val first = interval.ms(clock(), calibrating.now.tickMs(config.tickMs / MS_PER_S))
        return ms(from - samples(config.padMs) + samples(first) - count).toDouble()
    }

    private fun draft(block: FunBlock) = block.parts.joinToString("") { it.text }.ifBlank { null }

    private fun run(job: Job): Outcome = when (job) {
        is Job.Tick -> {
            if (prefixOf !== job.part) recognizer.partEnd()
            prefixOf = job.part
            Outcome(recognizer.tick(job.pcm, job.part.from.toInt(), (job.to - job.part.from).toInt(), false))
        }
        is Job.Final -> {
            if (prefixOf !== job.part) recognizer.partEnd()
            val part = job.part
            val result = recognizer.tick(job.pcm, part.from.toInt(), (part.to - part.from).toInt(), true)
            if (result != null) {
                recognizer.partEnd()
                prefixOf = null
            } else {
                prefixOf = part
            }
            Outcome(result)
        }
        is Job.Whole -> {
            val b = job.block
            val result = recognizer.whole(job.pcm, b.from.toInt(), (b.to - b.from).toInt(), job.draft, job.banned)
            when {
                result == null -> Outcome(null)
                job.banned.isNotEmpty() -> Outcome(result, clean(result.text))
                else -> when (val fix = blocked.fix(result.text)) {
                    is Fix.Clean -> Outcome(result, fix.text)
                    is Fix.Redecode -> Outcome(result, clean(result.text), fix.phrases)
                }
            }
        }
    }

    private fun apply(job: Job, outcome: Outcome) {
        val result = outcome.result
        val hot = tier != Tier.STREAM
        when (job) {
            is Job.Tick -> if (result != null) {
                ticks++
                tickMs += result.ms
                job.part.ticks++
                if (!job.part.final) job.part.text = result.text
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
            if (job.banned.isNotEmpty()) {
                // the second try cut short: the first's text, the phrase taken out
                b.whole = redo.remove(b)?.second
            } else if (job.cut == Cut.TICK_DUE) {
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
        val again = outcome.redo.isNotEmpty() &&
            (releasedAt < 0 || clock() - releasedAt + calibrating.now.wholeMs(seconds(b.to - b.from)) <= config.releaseBudgetMs)
        if (again) redo[b] = outcome.redo to outcome.text else b.whole = outcome.text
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
        val chosen = FunRelease.plan(
            pending.map { calibrating.now.wholeMs(seconds(it.to - it.from)) },
            pending.lastOrNull() === blocks.lastOrNull(),
            config.releaseBudgetMs,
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

    // what is final is typed; the rest is lost
    private fun giveUp() {
        givenUp = true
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
                blocks.size, ms(count.toLong()), tickMs, partEndMs, wholeMs, intervalMin, intervalMax, backlogMax, slowed, givenUp,
            )
        }
        tell()
        out.timing(timing)
        return false
    }

    private fun tell() {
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
                closing += Triple(b, whole ?: b.parts.filter { it.final }.joinToString("") { it.text }, whole != null)
            }
            val open = blocks.filter { !it.closed }
            live = open.joinToString("") { b -> b.whole ?: b.parts.joinToString("") { it.text } }
            liveFrom = open.firstOrNull()?.from ?: count.toLong()
            to = count.toLong()
        }
        tell()
        for ((b, raw, clean) in closing) {
            val text = (if (clean) raw else clean(raw)).let { if (quiet.keeps(it, b.from, b.to)) it else "" }
            if (text.isNotEmpty() || shown.isNotEmpty()) out.closed(text)
            shown = ""
        }
        val text = clean(live).let { if (quiet.keeps(it, liveFrom, to)) it else "" }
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
                is Fix.Redecode -> t = VoiceBlocking.deleted(t, fix.phrases)
            }
        }
        return ""
    }

    private companion object {
        const val INITIAL_S = 10
        const val MAX_ABORTS = 2
        const val CLEAN_TRIES = 3
        const val MS_PER_S = 1000.0
    }
}
