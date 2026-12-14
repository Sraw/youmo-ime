/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine

import android.os.Bundle
import android.os.Debug
import android.os.SystemClock
import android.text.TextPaint
import android.util.Log
import androidx.test.platform.app.InstrumentationRegistry
import org.fcitx.fcitx5.android.core.RustEngineFiles
import org.fcitx.fcitx5.android.core.ThisDevice
import org.fcitx.fcitx5.android.data.pack.AppData
import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.learn.Simplifier
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.fcitx.fcitx5.android.host.ChineseConverter
import org.fcitx.fcitx5.android.host.OpenCCData
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File
import java.util.concurrent.Executor

/**
 * Kotlin's engine and Rust's (through JNA, and through [org.fcitx.fcitx5.android.engine.rs.JniDoor]) on the same keys
 * from the same seeded user data, each in a copy of its own, on this thread. Per key: the whole key as the bridge runs
 * it (the event, then `inkEnded` and a table's keyboard as the bridge follows them, and in 繁體 `withheldOf` for the
 * forms the conversion changes, a page's at once as the host's filters ask), its door calls, and Rust's time inside them, so the boundary is the rest.
 * `doorParity` also types both engines key by key and compares the snapshot, `candidates(0, 50)` and the first page's
 * offers. Runs only when asked (`-e doorSet <set>`; the arguments in dev/design/p4-work/p4b-jni.md); `doorSplit` also writes the event's own share. `doorKeys wubi` and
 * `stroke` type a set's text in 五笔 codes and strokes, which the table and stroke data on this phone give; `doorSoak`
 * (G10) types that many keys on Rust's engine alone and writes its PSS every [SOAK_EVERY].
 */
class EngineDoorBenchmark {

    private val args = InstrumentationRegistry.getArguments()
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext

    private fun say(line: String) {
        Log.i(TAG, line)
        instrumentation.sendStatus(0, Bundle().apply { putString("stream", "$line\n") })
    }

    private enum class Path { KOTLIN, JNA, JNI }

    // the keys' time, the same for every engine, so what they learn is too
    private class KeyClock : Clock {
        var keys = 0L
        override fun now() = BASE + keys * KEY_MS
        override fun offset(at: Long) = OFFSET
        override fun uptimeMillis() = UPTIME + keys * KEY_MS
    }

    private val set = args.getString("doorSet")
    private val im = args.getString("doorIm") ?: InputMethodCatalog.PINYIN
    private val keys = args.getString("doorKeys") ?: "plain"
    private val level = ModelLevel.entries.first { it.key.equals(args.getString("doorLevel") ?: "medium", ignoreCase = true) }
    private val traditional = args.getString("doorTraditional") == "true"
    private val pairs = args.getString("doorPairs")?.toInt() ?: PAIRS
    private val limit = args.getString("doorLimit")?.toInt() ?: Int.MAX_VALUE
    private val paths = (args.getString("doorPaths") ?: "kotlin,jna,jni").split(',').map { Path.valueOf(it.uppercase()) }
    private val parity = args.getString("doorParity") != "false"
    private val seed = args.getString("doorSeed")?.let { File(context.filesDir, it) }
    private val scheme = args.getString("doorScheme")
    private val soak = args.getString("doorSoak")?.toInt()
    private val split = args.getString("doorSplit") == "true"

    private val out = checkNotNull(context.getExternalFilesDir("door")) { "external storage unavailable" }
    private val name = "$set-${im.substringAfter("engine-")}-$keys-${level.key.lowercase()}${if (traditional) "-tw" else ""}"
    private val converter by lazy { ChineseConverter.s2tw(OpenCCData.read(AppData.map("engine/opencc-s2tw.data"))) }
    private val inPlace = Executor { it.run() }

    // a commit's context read after the key, as the app reads it off the key (Kotlin's thread, Rust's between keys)
    private class Between : Executor {
        private val queued = ArrayDeque<Runnable>()
        override fun execute(command: Runnable) {
            queued.addLast(command)
        }

        fun drain() {
            while (queued.isNotEmpty()) queued.removeFirst().run()
        }
    }

    private val between = mutableMapOf<EngineDoors, Between>()

    @Test
    fun run() {
        assumeTrue("pass -e doorSet <name> to run", set != null)
        val samples = samples()
        if (soak != null) return soak(samples, soak)
        say("door $name: ${samples.size} inputs, paths $paths, pairs $pairs, kernel ${ThisDevice.kernelName}")
        if (parity) parity(samples)
        val extra = File(out, "$name.extra.tsv").bufferedWriter()
        File(out, "$name.keys.tsv").bufferedWriter().use { w ->
            w.write("run\tpath\tinput\tkey\ttotal_ns\tcore_ns\tcalls\tfirst_after_commit\tevent_ns\tevent_core_ns\n")
            extra.write("run\tpath\twhat\ttotal_ns\tcore_ns\n")
            // A B C C B A ...: heat and clocks spread over every path
            for (pair in 0 until pairs) {
                val order = if (pair % 2 == 0) paths else paths.reversed()
                for (path in order) timed(path, "$pair", samples, w, extra)
            }
        }
        extra.close()
        say("door $name: wrote ${File(out, "$name.keys.tsv")}")
    }

    // input<TAB>expected<TAB>tag[<TAB>context], as EvalSet reads it; a set pushed to door/<set>.tsv before the test assets
    private fun samples(): List<Pair<String, String>> {
        val pushed = File(out, "$set.tsv")
        val reader = if (pushed.isFile) pushed.bufferedReader() else instrumentation.context.assets.open("$set.tsv").bufferedReader()
        val rows = reader.useLines { lines ->
            lines.filter { it.isNotBlank() && !it.startsWith("#") }.map { it.split('\t') }.toList()
        }
        return when (keys) {
            // the expected text typed word by word in codes, no context: a table's and strokes' inputs are short
            "wubi" -> rows.flatMap { wubi(it.getOrElse(1) { "" }) }.map { it to "" }.take(limit)
            "stroke" -> rows.flatMap { strokes(it.getOrElse(1) { "" }) }.map { it to "" }.take(limit)
            else -> rows.map { it[0] to it.getOrElse(3) { "" } }.take(limit)
        }
    }

    // 86's table: each text's shortest code of its keys, the longest words first, up to 4 characters
    private val wubiCodes by lazy {
        val table = CodeTable.load(AppData.map("${InputMethodCatalog.TABLE_DIR}/wbx.data"), verify = false)
        val keys = TableDictionary(table).keys
        HashMap<String, String>().also { map ->
            for (i in 0 until table.size) {
                val code = table.code(i)
                if (code.all { it in keys } && map[table.text(i)].let { it == null || it.length > code.length }) map[table.text(i)] = code
            }
        }
    }

    private fun wubi(text: String): List<String> {
        val out = ArrayList<String>()
        var i = 0
        while (i < text.length) {
            val n = (minOf(WORD_MAX, text.length - i) downTo 1).firstOrNull { text.substring(i, i + it) in wubiCodes }
            if (n == null) i++ else out += wubiCodes.getValue(text.substring(i, i + n)).also { i += n }
        }
        return out
    }

    private val strokeOrders by lazy {
        Strokes(CodeTable.load(AppData.map(InputMethodCatalog.STROKE_DATA), verify = false)) { 0f }
    }

    // two characters an input, each by its first strokes, 分词 between: as 笔画 is typed
    private fun strokes(text: String): List<String> = text.filter { strokeOrders.ordersOf(it.code).isNotEmpty() }.chunked(2).map { word ->
        word.map { strokeOrders.ordersOf(it.code).first().take(STROKES_A_CHAR) }.joinToString("${StrokeKeys.SPLIT}")
    }

    private fun code(c: Char): Int = when (keys) {
        "nine" -> if (im == InputMethodCatalog.ENGLISH) Keyboard.nineKey(c, upper = false) else if (c in 'a'..'z') Keyboard.pinyinNineKey(NINE_DIGITS[c - 'a']) else c.code
        "18" -> if (c in 'a'..'z') Keyboard.pinyin18Key(NineKeyLetters.G18.key(c)) else c.code
        "sp14" -> if (c in 'a'..'z' || c == ';') Keyboard.shuangpin14Key(NineKeyLetters.G14.key(c)) else c.code
        "stroke" -> Keyboard.strokeInputKey(if (c == StrokeKeys.SPLIT) c else StrokeKeys.CHARS[Strokes.KEYS.indexOf(c)])
        else -> c.code
    }

    private fun userDir(path: Path): File = File(context.cacheDir, "door-${path.name.lowercase()}").apply {
        deleteRecursively()
        seed?.takeIf { it.isDirectory }?.copyRecursively(this)
        mkdirs()
    }

    private fun settings() = EngineSettings().copy(modelLevel = level).let { s -> scheme?.let { s.copy(shuangpin = it) } ?: s }

    private fun simplifier() = context.assets.let { a ->
        Simplifier.read(a.open("learn/TSCharacters.txt").use { it.readBytes() }, a.open("learn/STCharacters.txt").use { it.readBytes() })
    }

    private fun make(path: Path, clock: KeyClock): EngineDoors {
        val dir = userDir(path)
        val later = Between()
        val engines = when (path) {
            Path.KOTLIN -> Engines(
                AppData::map, JvmFiles(dir), kernel = ThisDevice.kernel, warmUps = inPlace, contextReads = later,
                textShows = TextPaint()::hasGlyph, simplifier = ::simplifier, clock = clock, background = inPlace, offHostThread = null,
            )
            else -> RustEngines(
                RustEngines.Parts(
                    open = RustEngineFiles::open, userDir = dir, textShows = TextPaint()::hasGlyph, simplifier = true, clock = clock,
                    background = false, packUnavailable = RustEngineFiles::unavailable, jni = path == Path.JNI, between = later,
                ),
            )
        }
        between[engines] = later
        engines.settings = settings()
        engines.make(im)
        // the field's start, as the app reports it: Kotlin's warm-ups (笔画's word buckets among them) run here
        engines.context(im, "", learning = true)
        later.drain()
        return engines
    }

    /** One key as the bridge answers and follows it; the door calls it made. */
    // the event's own share of the key (total, and Rust's core in it), so the follow-ups' is the rest
    private var eventNanos = 0L
    private var eventCoreNanos = 0L

    private fun key(e: EngineDoors, event: Int, arg: Int): Snapshot {
        // read only when asked: the stats' own calls would count in Rust's key
        val rust = (e as? RustEngines)?.takeIf { split }
        val before = rust?.doorStats
        val t0 = SystemClock.elapsedRealtimeNanos()
        val s = e.onEvent(im, event, arg)
        eventNanos = SystemClock.elapsedRealtimeNanos() - t0
        val after = rust?.doorStats
        eventCoreNanos = if (before != null && after != null) (after.coreNanos - before.coreNanos).toLong() else -1
        if (InputMethodCatalog.writesOnKeys(im)) e.inkEnded
        if (im in InputMethodCatalog.TABLES) e.tableKeyboard(im)
        if (traditional) {
            // as the host's filters ask: a page's forms in one call, the preedit's in another, then each form missed alone
            for (texts in listOf(listOf(s.preedit), s.candidates)) {
                val page = converter.page(texts, e::withheldOf)
                texts.forEach { text -> page.converted[text] ?: converter.convert(text) { page.forms[it] ?: e.withheld(it) } }
            }
        }
        return s
    }

    private fun type(e: EngineDoors, clock: KeyClock, input: String, context: String, each: (Int, () -> Snapshot) -> Unit) {
        e.onEvent(im, EngineEvent.RESET, 0)
        if (context.isNotEmpty()) e.context(im, context, learning = true)
        val later = between.getValue(e)
        later.drain()
        input.forEachIndexed { i, c ->
            clock.keys++
            each(i) { key(e, EngineEvent.CHAR, code(c)) }
            later.drain()
        }
        clock.keys++
        // the first candidate committed, as typing does: what is learned and read ahead counts at the next input's keys
        each(input.length) { key(e, EngineEvent.PICK, 0) }
        later.drain()
    }

    private fun timed(path: Path, run: String, samples: List<Pair<String, String>>, w: java.io.Writer, extra: java.io.Writer) {
        val clock = KeyClock()
        val made = SystemClock.elapsedRealtimeNanos()
        val e = make(path, clock)
        val p = path.name.lowercase()
        // the engine made, its input method made and the field started: the first in this process is cold
        extra.write("$run\t$p\tmake\t${SystemClock.elapsedRealtimeNanos() - made}\t-1\n")
        val rust = e as? RustEngines
        try {
            samples.take(WARM_UP).forEach { (input, ctx) -> type(e, clock, input, ctx) { _, k -> k() } }
            var committed = false
            samples.forEach { (input, ctx) ->
                type(e, clock, input, ctx) { i, k ->
                    val before = rust?.doorStats
                    val t0 = SystemClock.elapsedRealtimeNanos()
                    k()
                    val total = SystemClock.elapsedRealtimeNanos() - t0
                    val after = rust?.doorStats
                    val core = if (before != null && after != null) (after.coreNanos - before.coreNanos).toLong() else total
                    val calls = if (before != null && after != null) (after.calls - before.calls).toLong() else -1
                    w.write("$run\t$p\t$input\t$i\t$total\t$core\t$calls\t${if (committed && i == 0) 1 else 0}\t$eventNanos\t$eventCoreNanos\n")
                    committed = i == input.length
                    // N3: the long list after the input's last key, before its commit
                    if (i == input.length - 1) {
                        val b = rust?.doorStats
                        val t = SystemClock.elapsedRealtimeNanos()
                        e.candidates(im, 0, PAGE)
                        val d = SystemClock.elapsedRealtimeNanos() - t
                        val a = rust?.doorStats
                        extra.write("$run\t$p\tcandidates50\t$d\t${if (a != null && b != null) (a.coreNanos - b.coreNanos).toLong() else d}\n")
                    }
                }
            }
        } finally {
            e.close()
            e.awaitWrites(CLOSE_WAIT_MS)
            between.remove(e)
        }
    }

    // G10: Rust's alone over the inputs again and again; PSS, the native heap and the panics every SOAK_EVERY keys
    private fun soak(samples: List<Pair<String, String>>, keys: Int) {
        val clock = KeyClock()
        val e = make(Path.JNA, clock) as RustEngines
        var typed = 0
        var panics = 0
        File(out, "$name.soak.tsv").bufferedWriter().use { w ->
            w.write("keys\tpss_kb\tnative_alloc_kb\tpanics\tbusy\n")
            fun row() {
                panics = e.panics
                w.write("$typed\t${Debug.getPss()}\t${Debug.getNativeHeapAllocatedSize() / KIB}\t$panics\t${e.busy}\n")
                w.flush()
            }
            row()
            try {
                for ((input, ctx) in generateSequence { samples }.flatten()) {
                    if (typed >= keys) break
                    type(e, clock, input, ctx) { _, k ->
                        k()
                        if (++typed % SOAK_EVERY == 0) row()
                    }
                }
            } finally {
                e.close()
                e.awaitWrites(CLOSE_WAIT_MS)
                between.remove(e)
            }
            // closed: awaitWrites frees the handle, so the close comes first; busy back to 0
            row()
        }
        say("door $name: soak $typed keys, panics $panics")
    }

    // G7: both engines key by key; every difference a line, none passes
    private fun parity(samples: List<Pair<String, String>>) {
        val kc = KeyClock()
        val rc = KeyClock()
        val kotlin = make(Path.KOTLIN, kc)
        val rust = make(Path.JNA, rc)
        var keysCompared = 0
        val diffs = mutableListOf<String>()
        try {
            samples.forEach { (input, ctx) ->
                val answers = mutableListOf<Snapshot>()
                type(kotlin, kc, input, ctx) { _, k -> answers += k() }
                var at = 0
                type(rust, rc, input, ctx) { i, k ->
                    val r = k()
                    val ks = answers[at++]
                    keysCompared++
                    if (r != ks) diffs += "$input\t$i\tsnapshot\t$ks\t$r"
                }
                // compared after the commit too: what was learned shows here
                val kPage = kotlin.candidates(im, 0, PAGE)
                val rPage = rust.candidates(im, 0, PAGE)
                if (kPage != rPage) diffs += "$input\t-\tcandidates\t$kPage\t$rPage"
                for (j in kPage.indices.take(FIRST_PAGE)) {
                    val ko = kotlin.offers(im, j)
                    val ro = rust.offers(im, j)
                    if (ko != ro) diffs += "$input\t$j\toffers\t$ko\t$ro"
                }
            }
        } finally {
            for (e in listOf(kotlin, rust)) {
                e.close()
                e.awaitWrites(CLOSE_WAIT_MS)
                between.remove(e)
            }
        }
        File(out, "$name.g7.tsv").writeText(diffs.joinToString("\n", postfix = if (diffs.isEmpty()) "" else "\n"))
        say("door $name: G7 $keysCompared keys, ${diffs.size} differences")
    }

    private companion object {
        const val TAG = "EngineDoorBench"
        const val PAIRS = 5
        const val WARM_UP = 20
        const val PAGE = 50
        const val FIRST_PAGE = 10
        const val CLOSE_WAIT_MS = 10_000L
        const val BASE = 1_765_000_000_000L
        const val UPTIME = 1_000_000L
        const val KEY_MS = 300L
        const val OFFSET = 8 * 3_600_000
        const val WORD_MAX = 4
        const val STROKES_A_CHAR = 6
        const val NINE_DIGITS = "22233344455566677778889999"
        const val SOAK_EVERY = 5_000
        const val KIB = 1024
    }
}
