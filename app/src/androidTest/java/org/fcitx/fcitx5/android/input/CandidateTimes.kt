/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.graphics.PointF
import android.os.Debug
import android.os.Process
import android.os.SystemClock
import android.view.MotionEvent
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.pinyin.RareCharsManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.user.RareChoice
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardPerfBaselineTest.Companion.host
import org.fcitx.fcitx5.android.input.KeyboardPerfBaselineTest.Companion.imePkg
import org.fcitx.fcitx5.android.input.KeyboardPerfBaselineTest.Companion.instrumentation
import org.fcitx.fcitx5.android.input.KeyboardPerfBaselineTest.Companion.shell
import java.util.Locale
import java.util.concurrent.ConcurrentLinkedQueue

/*
 * The engine end to end (rust-p4-android.md §6.1, §6.2): a key's lift to the host's next candidates, the Rust
 * engine's (the column says RUST, as runs before told the engine). `perfOnly=engine`: whole
 * sentences of pinyin-chat typed key by key, then the process's memory and CPU, then codes of 五笔 and 笔画; `cold`: the host started by this
 * process's first connection to READY, then the first key; `g12`: 生僻字屏蔽 on, a few keys, and the provider's `get`.
 */

/** When the host emitted each candidate list, System.nanoTime. */
internal class CandidateTimes : AutoCloseable {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
    private val at = ConcurrentLinkedQueue<Long>()

    init {
        val flow = HostDaemon.connect(NAME).runImmediately { eventFlow }
        scope.launch { flow.collect { if (it is HostEvent.Candidates || it is HostEvent.Paged) at += System.nanoTime() } }
    }

    /** The first list at or after [from]; null past [waitMs]. */
    fun after(from: Long, waitMs: Long = WAIT_MS): Long? {
        val until = SystemClock.uptimeMillis() + waitMs
        while (true) {
            at.firstOrNull { it >= from }?.let { return it }
            if (SystemClock.uptimeMillis() > until) return null
            SystemClock.sleep(1)
        }
    }

    fun clear() = at.clear()

    override fun close() {
        scope.cancel()
        HostDaemon.disconnect(NAME)
    }

    private companion object {
        const val NAME = "KeyboardPerf.engine"
        const val WAIT_MS = 3_000L
    }
}

// the column kept for the logs read before: the only engine there is
private const val ENGINE_IN_USE = "RUST"

/** One tap; ms from its lift (or its down, if the list came before the lift) to the next candidates; null if none came. */
private fun KeyboardPerfBaselineTest.tapToCandidates(times: CandidateTimes, key: PointF): Double? {
    val down = SystemClock.uptimeMillis()
    val downNs = System.nanoTime()
    inject(MotionEvent.ACTION_DOWN, key, down, down)
    SystemClock.sleep(TAP_HOLD_MS)
    val upNs = System.nanoTime()
    inject(MotionEvent.ACTION_UP, key, down, SystemClock.uptimeMillis())
    val at = times.after(downNs) ?: return null
    return (at - if (at >= upNs) upNs else downNs) / NANOS_A_MS
}

private fun line(values: List<Double>): String {
    val s = values.sorted()
    fun q(p: Double) = if (s.isEmpty()) Double.NaN else s[minOf(s.size - 1, (p * s.size).toInt())]
    return "n ${s.size}\tp50 %.2f\tp95 %.2f\tp99.9 %.2f\tmax %.2f".format(Locale.ROOT, q(0.5), q(0.95), q(0.999), s.lastOrNull() ?: Double.NaN)
}

/** pinyin-chat's first [runs] sentences after [WARM_SENTENCES], typed on 26 keys, each committed with space. */
internal fun KeyboardPerfBaselineTest.engineRows() {
    fresh()
    val sentences = instrumentation.context.assets.open("pinyin-chat.tsv").bufferedReader().useLines { lines ->
        lines.filter { it.isNotBlank() && !it.startsWith("#") }.map { it.substringBefore('\t').filter { c -> c in 'a'..'z' } }
            .filter { it.length >= MIN_LETTERS }.take(WARM_SENTENCES + runs).toList()
    }
    val at = ('a'..'z').associateWith { keyAt(onKeyboard().text("$it")) }
    val space = keyAt(onKeyboard().res(imePkg, "button_space"))
    val every = ArrayList<Double>()
    val long = ArrayList<Double>()
    val last = ArrayList<Double>()
    val commit = ArrayList<Double>()
    var missed = 0
    val engine = ENGINE_IN_USE
    CandidateTimes().use { times ->
        var cpuFrom = 0.0
        sentences.forEachIndexed { n, sentence ->
            if (n == WARM_SENTENCES) cpuFrom = ProcessCpu.ms()
            val keys = sentence.map { c -> tapToCandidates(times, at.getValue(c)).also { SystemClock.sleep(KEY_GAP_MS) } }
            val committed = tapToCandidates(times, space)
            settle()
            scenario.onActivity { it.field.setText("") }
            settle()
            times.clear()
            if (n < WARM_SENTENCES) return@forEachIndexed
            missed += keys.count { it == null } + if (committed == null) 1 else 0
            every += keys.filterNotNull()
            long += keys.drop(LONG_FROM).filterNotNull()
            keys.last()?.let { last += it }
            committed?.let { commit += it }
        }
        val cpu = ProcessCpu.ms() - cpuFrom
        log("engine\tevery key\t$engine\t${line(every)}\tmissed $missed")
        log("engine\tkeys past the ${LONG_FROM}th\t$engine\t${line(long)}")
        log("engine\tlast key of a sentence\t$engine\t${line(last)}")
        log("engine\tspace's commit\t$engine\t${line(commit)}")
        log("engine\traw\t$engine\t${every.joinToString(",") { "%.3f".format(Locale.ROOT, it) }}")
        log("engine\tcpu\t$engine\tprocess %.0f ms for ${every.size} keys and ${commit.size} commits".format(Locale.ROOT, cpu))
        log("engine\tnative allocated\t$engine\t${Debug.getNativeHeapAllocatedSize() / KIB} kB")
    }
    memory("engine $engine, after the sentences")
    // the mappings apart: the blobs mapped, not copied, show under .so and other mmap
    shell("dumpsys meminfo ${Process.myPid()}").lines().filter { l -> MEMINFO_ROWS.any { l.trimStart().startsWith(it) } }
        .forEach { log("engine\tmeminfo\t$engine\t${it.trim().replace(Regex("\\s+"), " ")}") }
    tableRows()
}

/** 五笔's and 笔画's lines: [runs] codes typed, each committed with space (the test's putBack restores the input methods). */
private fun KeyboardPerfBaselineTest.tableRows() {
    host { setEnabledIme((enabledIme().map { it.uniqueName } + InputMethodCatalog.WUBI + InputMethodCatalog.STROKE).distinct().toTypedArray()) }
    codeRow(InputMethodCatalog.WUBI, "五笔", WUBI_CODES)
    codeRow(InputMethodCatalog.STROKE, "笔画", STROKE_CODES)
}

private fun KeyboardPerfBaselineTest.codeRow(im: String, name: String, codes: List<String>) {
    host { activateIme(im) }
    settle()
    val at = codes.flatMap { it.toList() }.distinct().associateWith { keyAt(onKeyboard().text("$it")) }
    val space = keyAt(onKeyboard().res(imePkg, "button_space"))
    val every = ArrayList<Double>()
    val commit = ArrayList<Double>()
    var missed = 0
    CandidateTimes().use { times ->
        repeat(WARM_SENTENCES + runs) { n ->
            val keys = codes[n % codes.size].map { c -> tapToCandidates(times, at.getValue(c)).also { SystemClock.sleep(KEY_GAP_MS) } }
            val committed = tapToCandidates(times, space)
            settle()
            times.clear()
            if (n < WARM_SENTENCES) return@repeat
            missed += keys.count { it == null } + if (committed == null) 1 else 0
            every += keys.filterNotNull()
            committed?.let { commit += it }
        }
    }
    scenario.onActivity { it.field.setText("") }
    log("engine\t$name, every key\t$ENGINE_IN_USE\t${line(every)}\tmissed $missed")
    log("engine\t$name, space's commit\t$ENGINE_IN_USE\t${line(commit)}")
}

// 我们 中国 工作 你好 什么 时间 今天 知道 可以 没有 问题 学习, three keys of each: the fourth may commit it
private val WUBI_CODES = listOf("trw", "khl", "aaw", "wqv", "wft", "jfu", "wyg", "tdu", "skn", "imd", "ukj", "ipn")

// 我 你 好 是 有 在 来 中 他 的
private val STROKE_CODES = listOf("丿一丨乛", "丿丨丿乛", "乛丿一乛", "丨乛一一", "一丿丨乛", "一丿丨一", "一丶丿一", "丨乛一丨", "丿丨乛丨", "丿丨乛一")

private val MEMINFO_ROWS = listOf("Native Heap", "Dalvik Heap", ".so mmap", ".dex mmap", "Other mmap", "TOTAL PSS", "TOTAL")

/** In a process am instrument has just started: the first connection starts the host; ms to READY. */
internal fun hostReady(): Pair<Long, Long> {
    val from = SystemClock.uptimeMillis()
    val conn = HostDaemon.connect(COLD)
    runBlocking { withTimeout(READY_WAIT_MS) { conn.runOnReady { } } }
    return (from - Process.getStartUptimeMillis()) to (SystemClock.uptimeMillis() - from)
}

/** After [hostReady] and the keyboard shown: the first key's candidates. */
internal fun KeyboardPerfBaselineTest.coldRows(ready: Pair<Long, Long>) {
    val engine = ENGINE_IN_USE
    val key = keyAt(onKeyboard().text("n"))
    val first = CandidateTimes().use { tapToCandidates(it, key) }
    log("cold\tstart\t$engine\tprocess to connect ${ready.first} ms\tconnect to READY ${ready.second} ms\tfirst key ${first?.let { "%.2f".format(Locale.ROOT, it) } ?: "none"} ms")
    HostDaemon.disconnect(COLD)
}

/** G12: 生僻字屏蔽 on (put back after), keys typed, then what the provider tells of the engine's mapped files. */
internal fun KeyboardPerfBaselineTest.g12Rows() {
    val levels = checkNotNull(RareCharsManager.levels) { "no charlevels in this APK" }
    val wasOn = RareCharsManager.load().on
    log("g12\tbefore\t$ENGINE_IN_USE\t${shell("content call --uri content://$imePkg.rust.engine --method get").replace('\n', ' ')}")
    try {
        RareCharsManager.update(listOf(RareChoice.Change.On(true)), levels)
        check(HostDaemon.restartFcitx()) { "the host did not restart" }
        showKeyboard()
        fresh()
        CandidateTimes().use { times ->
            "nihaoshijie".forEach { c -> tapToCandidates(times, keyAt(onKeyboard().text("$c"))) }
            tapToCandidates(times, keyAt(onKeyboard().res(imePkg, "button_space")))
        }
        settle()
        log("g12\tafter\t$ENGINE_IN_USE\t${shell("content call --uri content://$imePkg.rust.engine --method get").replace('\n', ' ')}")
    } finally {
        RareCharsManager.update(listOf(RareChoice.Change.On(wasOn)), levels)
        HostDaemon.restartFcitx()
        scenario.onActivity { it.field.setText("") }
    }
}

private const val COLD = "KeyboardPerf.cold"
private const val READY_WAIT_MS = 60_000L
private const val TAP_HOLD_MS = 30L
private const val KEY_GAP_MS = 60L
private const val NANOS_A_MS = 1e6
private const val KIB = 1024
private const val WARM_SENTENCES = 3
private const val MIN_LETTERS = 12
private const val LONG_FROM = 10
