/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.handwriting

import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.rs.RustBackspaceHold
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.InkHost
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.util.concurrent.Executor
import kotlin.random.Random

/**
 * The Rust board crate's golden file for ink being read and the keys typed beside it (lib/engine-rs/parity/touch/ink-keys*):
 * made-up strokes, keys, inputs and engine ends through [HandwritingRecognition] and [InkKeys], much of it while a read
 * is run; a line for each script line, what the recognizer, the engine and the keys were told. `-Pparity.record=true`
 * writes it anew. contract: read by lib/engine-rs/board/tests/ink_keys_parity.rs.
 * And with the engine typed into behind them ([Typed], ink-typed*): what the field and the bar hold after each line.
 * contract: read by lib/engine-rs/ffi-ohos/src/ink_tests.rs.
 */
class InkKeysParityTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../lib/engine-rs/parity")

    @Test
    fun kotlinOrdersInkAndKeysAsTheGoldenFileSays() = check("ink-keys", cases(Random(SEED), BUSY, "ran r#") + LEFT) { Run(it).all() }

    @Test
    fun kotlinTypesInkAndKeysInOrderAsTheGoldenFileSays() =
        check("ink-typed", cases(Random(SEED), TYPED, "ran $")) { lines -> InkHost(parity).use { Typed(lines, it).all() } }

    private fun check(name: String, made: List<String>, run: (List<String>) -> List<String>) {
        val input = File(parity, "touch/$name-in.txt")
        val output = File(parity, "touch/$name.tsv")
        if (System.getProperty("parity.record") == "true") {
            input.writeText(made.joinToString("") { "$it\n" })
            output.writeText(run(made).joinToString("") { "$it\n" })
        }
        assertEquals(input.readLines(), made)
        assertEquals(output.readLines(), run(input.readLines()))
    }

    private fun cases(random: Random, all: List<String>, ran: String): List<String> {
        // a run's end now and then, or most of the time
        var ops = all
        return List(OPS) { i ->
            if (i % 40 == 0) ops = if (random.nextInt(3) > 0) all else all + List(30) { ran }
            val ms = if (random.nextInt(5) == 0) 800 else random.nextInt(90)
            val op = ops[random.nextInt(ops.size)].replace("#", "$i").replace("~", "$ms").replace("@", "${random.nextInt(-2, 1)}")
            if ('$' in op) op.replace("$", CHARS.random(random).toString()) else op
        }
    }

    /**
     * One thread: a read being run goes on with the script's lines till its `ran`, as the main thread would meanwhile.
     * The worker takes its next task once the main thread has done what the last one posted.
     */
    private open class Run(private val lines: List<String>) : InkKeys.Pad, HandwritingRecognition.Reader {
        private val worker = ArrayDeque<Runnable>()
        private val main = ArrayDeque<Runnable>()
        private val out = ArrayList<String>()
        protected val told = ArrayList<String>()
        private var at = 0
        protected var now = 1000L
        private var echo = false

        override var loadable = true
        override val pad = InkPad()
        private val base = pad.piece
        protected var ended = base - 1
        private val recognition = HandwritingRecognition(Executor(worker::add), Executor(main::add), { ended }, this)
        protected val keys: InkKeys = InkKeys(recognition, this) { reading, piece -> delivered(reading, piece) }

        protected open fun delivered(reading: InkReading, piece: Int) {
            told += "reading ${reading.texts} ${piece - base}"
            if (echo) {
                echo = false
                press("engine")
            }
        }

        fun all(): List<String> {
            while (at < lines.size) {
                line(lines[at++].split(' '))
                while (worker.isNotEmpty()) {
                    worker.removeFirst().run()
                    while (main.isNotEmpty()) main.removeFirst().run()
                }
                // the script's end may come in a run
                if (out.size < lines.size) say()
            }
            return out
        }

        private fun say() {
            out += "${told.joinToString("; ").ifEmpty { "-" }}\t${state()}"
            told.clear()
        }

        protected open fun state() = "${recognition.busy} ${pad.piece - base} ${names(pad.finished)} ${pad.drawing} $wake"

        protected val wake get() = if (pad.wakeAt == InkPad.NEVER) "never" else "+${pad.wakeAt - now}"

        override fun load() = error("not asked for")

        override fun read(strokes: List<FloatArray>): InkReading? {
            told += "run ${names(strokes)}"
            say()
            while (at < lines.size) {
                val f = lines[at++].split(' ')
                if (f[0] == "ran") return if (f[1] == "-") null else InkReading(listOf(f[1]), doubleArrayOf(0.0))
                line(f)
                say()
            }
            return null
        }

        private fun names(strokes: List<FloatArray>) = strokes.joinToString(",", "[", "]") { it[0].toInt().toString() }

        // the pad's as KeyInk does them
        protected open fun line(f: List<String>) {
            if (f[0] in setOf("up", "tick", "press")) now += f.last().toLong()
            when (f[0]) {
                "down" -> {
                    pad.finishOff()
                    pad.down(f[1].toFloat(), 0f)
                }
                "move" -> pad.move(f[1].toFloat(), 0f)
                "up" -> {
                    pad.up(now)?.let(keys::read)
                    pad.finishLater(now)
                }
                "cancel" -> pad.cancel()
                "tick" -> pad.tick(now)
                "next" -> next()
                "restart" -> keys.restart()
                "ended" -> ended = pad.piece + f[1].toInt()
                "wipe" -> if (pad.ended(ended)) pad.finishOff()
                "loadable" -> loadable = f[1] == "1"
                "echo" -> echo = true
                "press" -> press(f[1])
                "ran" -> {}
                else -> error(f)
            }
        }

        protected open fun press(key: String): Unit = keys.onAction({ true }) {
            val hold = RustBackspaceHold()
            val backspace = KeySym(FcitxKeyMapping.FcitxKey_BackSpace)
            val took = keys.took(
                when (key) {
                    "backspace", "two" -> KeyAction.SymAction(backspace)
                    "repeat" -> KeyAction.SymAction(backspace, hold = hold)
                    "down" -> KeyAction.BackspaceDownAction(hold)
                    "other", "leave" -> KeyAction.LangSwitchAction
                    else -> KeyAction.HostKeyAction("a")
                },
            )
            told += "$key took=$took taken=${!hold.repeat(false)} busy=${recognition.busy}"
            // a key whose doing presses another
            if (key == "two") press("engine")
            if (key == "leave") keys.restart()
        }

        override fun undo(): Boolean {
            val read = pad.undo(now) ?: return false
            if (read.strokes.isEmpty()) pad.finishOff() else pad.finishLater(now)
            keys.read(read)
            return true
        }

        override fun next() {
            pad.finishOff()
            pad.next()
        }
    }

    /** What is read and pressed typed by the Kotlin host and engines. */
    private class Typed(lines: List<String>, private val host: InkHost) : Run(lines) {
        private var learning = true
        private var writtenOn = false

        init {
            host.new()
        }

        override fun state() = with(host) { listOf(field.replace("\n", "\\n"), preedit, page.joinToString(" "), im, "${pad.finished.size + if (pad.drawing) 1 else 0} $wake").joinToString("\t") }

        // the engine told, then the pad of what it ended: EngineBridge.followed, KeyInk.ended
        private fun engine(does: () -> Unit) {
            host.learning(learning)
            does()
            if (!InputMethodCatalog.writesOnKeys(host.im)) return
            ended = host.ended
            if (pad.ended(ended)) pad.finishOff()
        }

        override fun delivered(reading: InkReading, piece: Int) = engine { host.ink(Action.Ink(piece, reading)) }

        override fun line(f: List<String>) {
            when (f[0]) {
                // no letters are written on there
                "down" -> if (InputMethodCatalog.writesOnKeys(host.im)) {
                    writtenOn = true
                    super.line(f)
                }
                "cancel" -> {
                    pad.cancel()
                    if (pad.finished.isNotEmpty()) pad.finishLater(now)
                }
                "field" -> {
                    keys.restart()
                    engine { host.newField(learning) }
                }
                "learn" -> learning = f[1] == "1"
                "words" -> told += host.words
                else -> super.line(f)
            }
        }

        // BaseKeyboard.listened
        override fun press(key: String) {
            if (!writtenOn || !InputMethodCatalog.writesOnKeys(host.im)) return type(key)
            val action = when (key) {
                "backspace" -> KeyAction.SymAction(KeySym(FcitxKeyMapping.FcitxKey_BackSpace))
                "other", in METHODS -> KeyAction.LangSwitchAction
                else -> KeyAction.HostKeyAction(key)
            }
            keys.onAction({ true }) { if (!keys.took(action)) type(key) else told += "a stroke back" }
        }

        private fun type(key: String) {
            told += key
            when (key) {
                "other" -> {}
                in METHODS -> engine { host.switch(key) }
                "space" -> engine { host.key(KeySyms.SPACE) }
                "enter" -> engine { host.key(KeySyms.RETURN) }
                "backspace" -> engine { host.key(KeySyms.BACKSPACE) }
                else -> engine { host.key(key[0].code) }
            }
        }
    }

    private companion object {
        const val SEED = 20261208
        const val OPS = 6000

        // each as often as it stands: # the line's number, ~ some ms, @ a piece from the pad's
        val BUSY = listOf(
            10 to "down #", 1 to "move #", 14 to "up ~", 1 to "cancel", 3 to "tick ~", 1 to "next", 1 to "restart",
            2 to "ended @", 1 to "wipe", 1 to "loadable 0", 3 to "loadable 1", 1 to "echo", 4 to "press engine ~",
            8 to "press backspace ~", 3 to "press repeat ~", 2 to "press down ~", 1 to "press other ~", 2 to "press two ~",
            5 to "ran r#", 1 to "ran -",
        ).flatMap { (times, op) -> List(times) { op } }

        val METHODS = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.STROKE, InputMethodCatalog.ENGLISH)

        // the fixture's
        const val CHARS = "你好中国人一"

        // as BUSY; $ a character read
        val TYPED = (
            listOf(
                20 to "down #", 28 to "up ~", 1 to "cancel", 5 to "tick ~", 1 to "field", 1 to "learn 0", 3 to "learn 1", 1 to "words",
                6 to "press space ~", 10 to "press backspace ~", 1 to "press enter ~", 2 to "press other ~", 12 to "ran $", 1 to "ran -",
            ) + "nihao".map { 1 to "press $it ~" } + METHODS.map { 1 to "press $it ~" }
            ).flatMap { (times, op) -> List(times) { op } }

        // the only stroke taken back, then a key that leaves the field, both held: what was taken back is not the next input's
        val LEFT = List(9) { "ran -" } +
            listOf("loadable 1", "restart", "down 1", "up 0", "press backspace 0", "press leave 0", "ran r", "down 2", "up 0", "ran r")
    }
}
