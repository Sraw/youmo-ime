/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.nio.file.Files
import java.util.concurrent.Executor
import kotlin.random.Random

/**
 * Random typists at the door (G9): each input method's keys, backspace, paging, picks, a candidate's actions, the
 * field's context and settings changed, on Kotlin's engine and the Rust one's side by side over the app's data, every
 * step's snapshot, first page and offers held equal; no panic. `uat.fuzz.seeds`/`uat.fuzz.actions` (20, 10000).
 * Run by `uatFuzz`, apart from uatTest.
 */
class DoorFuzzTest {
    private val seeds = System.getProperty("uat.fuzz.seeds")?.toInt() ?: SEEDS
    private val actions = System.getProperty("uat.fuzz.actions")?.toInt() ?: ACTIONS
    private val roots = System.getProperty("uat.assets")!!.split(File.pathSeparator).map(::File)

    private class Typed(val im: String, val keys: List<Int>, val settings: (Random) -> EngineSettings)

    private val base = UatEngines.BASELINE.copy(modelLevel = ModelLevel.MEDIUM)

    private fun levels(r: Random) = base.copy(
        modelLevel = ModelLevel.entries[r.nextInt(ModelLevel.entries.size)],
        pageSize = listOf(5, 9).random(r),
        tables = mapOf("Wubi" to TableSettings(autoSelect = r.nextBoolean(), orderByUse = r.nextBoolean())),
    )

    private val letters = ('a'..'z').map { it.code }

    @Test fun pinyin() = fuzz(Typed(InputMethodCatalog.PINYIN, letters + '\''.code, ::levels))

    // the nine keys' digits under pinyin, as the app sends them: the engine types them on its nine-key session
    @Test fun nineKeys() = fuzz(Typed(InputMethodCatalog.PINYIN, (1..9).map { Keyboard.PINYIN_NINE.first + it }, ::levels))

    @Test fun shuangpin() = fuzz(Typed(InputMethodCatalog.SHUANGPIN, letters + ';'.code, ::levels))

    @Test fun table() = fuzz(Typed(InputMethodCatalog.WUBI, ('a'..'y').map { it.code } + 'z'.code, ::levels))

    @Test fun stroke() = fuzz(Typed(InputMethodCatalog.STROKE, Keyboard.STROKES.toList(), ::levels))

    private class Ticking : Clock {
        var at = 1_765_000_000_000L
        override fun now() = at
        override fun offset(at: Long) = 8 * 3_600_000
        override fun uptimeMillis() = at - 1_765_000_000_000L + 1000
    }

    private fun fuzz(t: Typed) {
        val unlike = ArrayList<String>()
        // a seed that throws is one more unlike, not the end of the seeds after it
        for (seed in 0 until seeds) {
            runCatching { run(t, seed) }
                .onSuccess { it?.let(unlike::add) }
                .onFailure { unlike += "${t.im} seed $seed threw: ${it.stackTraceToString()}" }
        }
        assertEquals("${t.im}: ${unlike.size} of $seeds seeds unlike\n" + unlike.joinToString("\n\n"), emptyList<String>(), unlike)
    }

    // the first step where the two answer unlike, with the steps before it; null where none does
    private fun run(t: Typed, seed: Int): String? {
        val dir = Files.createTempDirectory("fuzz").toFile()
        val clock = Ticking()
        val inPlace = Executor { it.run() }
        val kotlin = Engines(UatEngines::data, JvmFiles(File(dir, "k").apply { mkdirs() }), warmUps = inPlace, contextReads = inPlace, clock = clock, background = inPlace, offHostThread = null)
        val rust = RustEngines(RustEngines.Parts(open = { RustUatEngines.opened(roots, it) }, userDir = File(dir, "r").apply { mkdirs() }, clock = clock, background = false))
        val outcome = runCatching { typed(t, seed, clock, kotlin, rust) }
        // each closed whatever the other's close threw
        val closing = listOf(kotlin, rust).mapNotNull { e -> runCatching { e.close() }.exceptionOrNull() }
        // a directory deleted under a write still going fails later, blamed on another seed
        val settled = rust.awaitWrites(WAIT)
        if (settled) dir.deleteRecursively()
        val unsettled = if (settled) null else "${t.im} seed $seed: the Rust engine still writes after $WAIT ms; left $dir"
        val also = closing + listOfNotNull(unsettled?.let(::IllegalStateException))
        // the seed's own failure or divergence first: a close that threw and the writes not settled said with it
        outcome.exceptionOrNull()?.let { e ->
            also.forEach(e::addSuppressed)
            throw e
        }
        outcome.getOrNull()?.let { unlike -> return (listOf(unlike) + also.map { it.message ?: "$it" }).joinToString("\n") }
        also.firstOrNull()?.let { first ->
            also.drop(1).forEach(first::addSuppressed)
            throw first
        }
        return null
    }

    private fun typed(t: Typed, seed: Int, clock: Ticking, kotlin: EngineDoors, rust: RustEngines): String? {
        val typist = Typist(t, seed, kotlin, rust)
        for (e in listOf(kotlin, rust)) {
            e.settings = base
            e.onEvent(t.im, EngineEvent.RESET, 0)
            e.context(t.im, "")
        }
        repeat(actions) { n ->
            clock.at += 40 + typist.r.nextInt(400)
            (typist.act() ?: typist.looked())?.let { return it }
            if (n % CHECK_PANICS == 0) check(rust.panics == 0) { "${t.im} seed $seed: the Rust engine panicked by step $n" }
        }
        check(rust.panics == 0) { "${t.im} seed $seed: the Rust engine panicked" }
        return null
    }

    private class Typist(val t: Typed, val seed: Int, val kotlin: EngineDoors, val rust: EngineDoors) {
        val r = Random(seed * 7919L + t.im.hashCode())
        private val steps = ArrayDeque<String>()
        private var committed = ""
        private var shown = 0

        // the same call on both, the answers (or the classes of what they threw) compared; the messages in the report
        fun both(what: String, call: (EngineDoors) -> Any?): String? {
            steps.addLast(what)
            if (steps.size > HISTORY) steps.removeFirst()
            val k = runCatching { call(kotlin) }
            val s = runCatching { call(rust) }
            fun answer(r: Result<Any?>) = r.getOrNull()?.toString() ?: r.exceptionOrNull()?.let { "threw ${it.javaClass.simpleName}" }
            if (answer(k) == answer(s) && k.isSuccess == s.isSuccess) return null
            fun told(r: Result<Any?>) = answer(r) + r.exceptionOrNull()?.message?.let { ": $it" }.orEmpty()
            return "${t.im} seed $seed: $what\n kotlin ${told(k)}\n rust   ${told(s)}\n after ${steps.joinToString(" ")}"
        }

        private fun key() = t.keys.random(r).let { c -> both("k${Integer.toHexString(c)}") { it.onEvent(t.im, EngineEvent.CHAR, c) } }

        private fun event(name: String, event: Int, arg: Int = 0) = both(name) { it.onEvent(t.im, event, arg) }

        // the context from Kotlin's commit alone: both are called, the commit added once
        private fun pick(i: Int) = both("pick$i") { e ->
            e.onEvent(t.im, EngineEvent.PICK, i).also { s -> if (e === kotlin) committed = (committed + s.commit).takeLast(CONTEXT) }
        }

        fun act(): String? {
            val p = r.nextInt(100)
            return when {
                p < 55 -> key()
                p < 64 -> event("bs", EngineEvent.BACKSPACE)
                p < 69 -> event("pd", EngineEvent.PAGE_DOWN)
                p < 72 -> event("pu", EngineEvent.PAGE_UP)
                p < 81 && shown > 0 -> pick(r.nextInt(shown))
                p < 84 -> event("enter", EngineEvent.ENTER)
                p < 85 -> event("esc", EngineEvent.ESCAPE)
                p < 89 && shown > 0 -> (r.nextInt(shown) to ACTS.random(r)).let { (i, ev) -> event("act$ev@$i", ev, i) }
                p < 93 -> (committed.takeLast(r.nextInt(CONTEXT + 1)) to (r.nextInt(4) == 0)).let { (before, cleared) -> both("ctx'$before'$cleared") { it.context(t.im, before, cleared = cleared) } }
                p < 94 -> t.settings(r).let { s -> both("set${s.modelLevel}/${s.pageSize}") { it.settings = s; null } }
                p < 95 -> event("reset", EngineEvent.RESET)
                else -> key()
            }
        }

        // the first page and a candidate's offers, each engine asked the same number of times: an answer may hang on what was asked before
        fun looked(): String? {
            var page = 0
            both("page") { it.candidates(t.im, 0, PAGE).map { c -> c.text }.also { l -> page = l.size } }?.let { return it }
            shown = page
            return if (shown > 0) r.nextInt(shown).let { i -> both("offers@$i") { it.offers(t.im, i).sorted() } } else null
        }
    }

    private companion object {
        const val SEEDS = 20
        const val ACTIONS = 10_000
        const val HISTORY = 40
        const val CONTEXT = 8
        const val PAGE = 20
        const val CHECK_PANICS = 500
        const val WAIT = 30_000L
        val ACTS = listOf(EngineEvent.FORGET, EngineEvent.PIN, EngineEvent.UNPIN, EngineEvent.BLOCK, EngineEvent.DEMOTE, EngineEvent.UNDEMOTE)
    }
}
