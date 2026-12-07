/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.board

import android.content.SharedPreferences
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import androidx.core.content.edit
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.tinyEngineSide
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.debug.BoardRecorder
import org.fcitx.fcitx5.android.input.BoardLog
import org.fcitx.fcitx5.android.input.HostKeyboardRule
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.board.BoardDump.Kind
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileNotFoundException
import java.io.RandomAccessFile
import java.nio.channels.FileChannel
import kotlin.math.abs

/**
 * Each recording of `resources/board` (the debug build's BoardRecordProvider on an emulator) fed back through the
 * keyboard as the finger went, on the virtual clock, over the real engine on the app's data, twice over: the actions
 * must be the ones the device took (a held backspace's repeats one fewer or more at most), the edits and the field's
 * end too but for the few [OTHER_WORDS] names, and the actions, edits and end the golden's (`BOARD_RECORD=1` writes it anew).
 */
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class BoardReplayTest(private val name: String) {

    @get:Rule
    val host = HostKeyboardRule("board-replay")

    private val store: SharedPreferences get() = PreferenceManager.getDefaultSharedPreferences(appContext)
    private val prefsWere = HashMap(store.all)

    @After
    fun putBack() {
        BoardLog.sink = null
        store.edit(commit = true) {
            clear()
            prefsWere.forEach { (k, v) -> put(k, v) }
        }
    }

    @Test
    fun replaysAsTheDeviceTypedAndAsTheGoldenSays() {
        val file = File(DIR, "$name.board")
        assertTrue("$file: ${file.length()} bytes, over $MAX_BYTES", file.length() <= MAX_BYTES)
        val total = DIR.listFiles().orEmpty().filter { it.extension == "board" }.sumOf { it.length() }
        assertTrue("the corpus: $total bytes, over $MAX_CORPUS", total <= MAX_CORPUS)
        val dump = BoardDump.parse(file.readText())
        val first = replay(dump)
        // to read beside the recording when it differs
        File("build/board-replay/$name.out").apply { parentFile!!.mkdirs() }.writeText(first)
        host.down()
        assertEquals("replayed again", first, replay(dump))
        val device = runs(said(dump.lines, Kind.ACT))
        val here = runs(first.lines().filter { " act " in it }.map { it.substringAfter(" act ") })
        // a held key's repeats run on the device's timers, each a little late, so a long hold may end one short
        // (one run is one hold: the slack is at its end, where the finger lifted)
        assertTrue("the device's actions\n${device.joinToString("\n")}\nreplayed\n${here.joinToString("\n")}", same(device, here) { it.startsWith(BACKSPACE) && it.endsWith(" hold=1") })
        val other = OTHER_WORDS[name].orEmpty()
        val written = dump.lines.filterIsInstance<BoardDump.Said>().filter { it.kind == Kind.EDIT || it.kind == Kind.END }.map { "${it.kind.word} ${it.text}" }
        other.forEach { (there, _) -> assertTrue("$name: the device wrote no [$there]: take it off OTHER_WORDS", there in written) }
        val deviceWrote = runs(pressed(written.map { w -> other.firstOrNull { it.first == w }?.second ?: w }))
        val wrote = runs(pressed(first.lines().map { it.substringAfter(' ') }.filter { it.startsWith("edit ") || it.startsWith("end ") }))
        // as many delete keys as that hold's repeats were off, no more
        val heldOff = device.zip(here).count { (d, r) -> d.second != r.second }
        val wroteSame = same(deviceWrote, wrote) { it == DELETE_KEY } && deviceWrote.zip(wrote).count { (d, r) -> d.second != r.second } <= heldOff
        assertTrue("the device's edits and the field's end (OTHER_WORDS put in)\n${deviceWrote.joinToString("\n")}\nreplayed\n${wrote.joinToString("\n")}", wroteSame)
        val golden = File(DIR, "$name.golden")
        if (System.getenv("BOARD_RECORD") == "1") golden.writeText(first)
        assertEquals("$golden (BOARD_RECORD=1 writes it)", golden.takeIf { it.exists() }?.readText(), first)
    }

    private fun same(device: List<Pair<String, Int>>, here: List<Pair<String, Int>>, slack: (String) -> Boolean) = device.size == here.size &&
        device.zip(here).all { (d, r) -> d.first == r.first && (d.second == r.second || slack(d.first) && abs(d.second - r.second) <= 1) }

    // a key's down and its up as one press, so a held key's presses make a run
    private fun pressed(edits: List<String>): List<String> = buildList {
        var i = 0
        while (i < edits.size) {
            val e = edits[i]
            if (e.startsWith(KEY_DOWN) && edits.getOrNull(i + 1) == "edit key up " + e.removePrefix(KEY_DOWN)) {
                add("edit key " + e.removePrefix(KEY_DOWN))
                i += 2
            } else {
                add(e)
                i++
            }
        }
    }

    // repeats as one: (action, how many in a row)
    private fun runs(acts: List<String>): List<Pair<String, Int>> = acts.fold(mutableListOf()) { out, a ->
        out.apply { if (lastOrNull()?.first == a) set(lastIndex, a to last().second + 1) else add(a to 1) }
    }

    private fun said(lines: List<BoardDump.Line>, kind: Kind) = lines.filterIsInstance<BoardDump.Said>().filter { it.kind == kind }.map { it.text }

    /** What came out, each line after the touches before it: the actions, the edits, the field at the end. */
    private fun replay(dump: BoardDump): String {
        dump.display?.let { RuntimeEnvironment.setQualifiers("w${it.widthDp}dp-h${it.heightDp}dp-${if (it.landscape) "land" else "port"}-${it.dpi}dpi") }
        store.edit(commit = true) {
            clear()
            dump.prefs.forEach { put(it.key, it.value) }
        }
        val fields = dump.lines.filterIsInstance<BoardDump.Field>()
        val field = requireNotNull(fields.firstOrNull()) { "no field line: record with a debug build that writes the open field at start" }
        // a field started before the host was ready names none: the one it then told
        val im = field.im.ifEmpty {
            said(dump.lines, Kind.REPLY).firstOrNull { it.startsWith("im ") }?.removePrefix("im ")?.trim('"') ?: field.enabled.first()
        }
        val h = host.up({ home -> tinyEngineSide(home, ::blob) })
        h.service.postFcitxJob {
            setEnabledIme(field.enabled.ifEmpty { listOf(im) }.toTypedArray())
            activateIme(im)
        }
        host.until("$im on") { host.fcitx.inputMethodEntryCached.uniqueName == im }
        dump.packs?.let { TestShelves.use(text = "text" in it, voice = "voice" in it) }
        h.start(field.inputType, field.imeOptions, field.packageName) {
            it.setText(field.before + field.after)
            it.setSelection(field.selStart.coerceIn(0, it.length()), field.selEnd.coerceIn(0, it.length()))
        }
        host.synced()
        val keys = IntArray(2).also(h.keyboard::getLocationInWindow).let { k ->
            val root = IntArray(2).also(h.inputView::getLocationInWindow)
            BoardDump.Box(k[0] - root[0], k[1] - root[1], k[0] - root[0] + h.keyboard.width, k[1] - root[1] + h.keyboard.height)
        }
        // the device's insets may add room the keys here lack: the board is placed by its first key touched, to the
        // pixel, then every point moved as much (a key's spot rounded would move a tap's Touch.dy)
        val recorded = dump.lines.filterIsInstance<BoardDump.View>().firstOrNull()?.keys ?: keys
        val first = dump.lines.filterIsInstance<BoardDump.Touch>().flatMap { it.pointers }.firstOrNull { it.key != null }
        val (dx, dy) = first?.let { p -> onKey(p.key!!)?.let { (x, y) -> Math.round(x - p.x).toFloat() to Math.round(y - p.y).toFloat() } }
            ?: ((keys.left - recorded.left).toFloat() to (keys.top - recorded.top).toFloat())
        val start = SystemClock.uptimeMillis()
        val recorder = BoardRecorder(store, h.service.resources.configuration, start)
        BoardLog.sink = recorder
        var downAt = start
        for (line in dump.lines) {
            advanceTo(start + line.t)
            if (line is BoardDump.Touch && line.action == BoardDump.Action.DOWN) downAt = start + line.t
            play(line, field, start, downAt, dx, dy)
        }
        advanceTo(SystemClock.uptimeMillis() + SETTLE_MS)
        BoardLog.sink = null
        var touches = 0
        return BoardDump.parse(recorder.stop()).lines.mapNotNull { l ->
            when {
                l is BoardDump.Touch -> null.also { touches++ }
                l is BoardDump.Said && l.kind in setOf(Kind.ACT, Kind.EDIT, Kind.END) -> "$touches ${l.kind.word} ${l.text}"
                else -> null
            }
        }.joinToString("\n", postfix = "\n")
    }

    private fun play(line: BoardDump.Line, first: BoardDump.Field, start: Long, downAt: Long, dx: Float, dy: Float) {
        val h = host.h
        when (line) {
            is BoardDump.Touch -> {
                val e = event(line, start, downAt, start + line.t, dx, dy)
                h.inputView.dispatchTouchEvent(e)
                e.recycle()
                host.synced()
            }
            is BoardDump.Pref -> store.edit(commit = true) { put(line.key, line.value) }
            is BoardDump.Field -> if (line !== first) {
                if (line.restarting) h.turn() else h.restart(line.inputType)
                host.synced()
            }
            else -> Unit
        }
    }

    // a timer's task at a time, the host's answer to it in before the next: a held key's repeats stop as the device's
    // did once what was typed was gone
    private fun advanceTo(time: Long) {
        val looper = shadowOf(Looper.getMainLooper())
        repeat(MAX_TASKS) {
            val next = looper.nextScheduledTaskTime.toMillis()
            if (next == 0L || next > time) {
                SystemClock.uptimeMillis().let { if (time > it) host.h.advance(time - it) }
                host.synced()
                return
            }
            host.h.advance(maxOf(0L, next - SystemClock.uptimeMillis()))
            host.synced()
        }
        error("the main looper never idles: $MAX_TASKS timers run")
    }

    private fun event(t: BoardDump.Touch, start: Long, downAt: Long, at: Long, dx: Float, dy: Float): MotionEvent {
        val action = when (t.action) {
            BoardDump.Action.DOWN -> MotionEvent.ACTION_DOWN
            BoardDump.Action.UP -> MotionEvent.ACTION_UP
            BoardDump.Action.MOVE -> MotionEvent.ACTION_MOVE
            BoardDump.Action.POINTER_DOWN -> MotionEvent.ACTION_POINTER_DOWN
            BoardDump.Action.POINTER_UP -> MotionEvent.ACTION_POINTER_UP
            BoardDump.Action.CANCEL -> MotionEvent.ACTION_CANCEL
        } or (t.index shl MotionEvent.ACTION_POINTER_INDEX_SHIFT)
        val props = t.pointers.map { p -> MotionEvent.PointerProperties().apply { id = p.id; toolType = MotionEvent.TOOL_TYPE_FINGER } }
        fun coords(xy: List<Float>) = xy.chunked(2).map { (x, y) -> MotionEvent.PointerCoords().apply { this.x = x + dx; this.y = y + dy; pressure = 1f; size = 1f } }.toTypedArray()
        val now = coords(t.pointers.flatMap { listOf(it.x, it.y) })
        val first = t.history.firstOrNull()
        val e = MotionEvent.obtain(
            downAt, first?.let { start + it.t } ?: at, action, t.pointers.size, props.toTypedArray(), first?.let { coords(it.xy) } ?: now,
            0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0,
        )
        if (first != null) {
            t.history.drop(1).forEach { e.addBatch(start + it.t, coords(it.xy), 0) }
            e.addBatch(at, now, 0)
        }
        return e
    }

    // the key's box in the input view, as the canvas showing it has it now
    private fun onKey(spot: BoardDump.KeySpot): Pair<Float, Float>? {
        val h = host.h
        val root = IntArray(2).also(h.inputView::getLocationInWindow)
        for (c in KeyboardHarness.all(h.inputView).filterIsInstance<KeyboardCanvasView>().filter { it.isShown }) {
            val k = c.keyAt(spot.id, spot.copy) ?: continue
            val at = IntArray(2).also(c::getLocationInWindow)
            val b = k.bounds
            return (at[0] - root[0] + b.left + (b.right - b.left) * spot.fx).toFloat() to (at[1] - root[1] + b.top + (b.bottom - b.top) * spot.fy).toFloat()
        }
        return null
    }

    private fun SharedPreferences.Editor.put(key: String, value: Any?) {
        when (value) {
            null -> remove(key)
            is Boolean -> putBoolean(key, value)
            is Int -> putInt(key, value)
            is Long -> putLong(key, value)
            is Float -> putFloat(key, value)
            is String -> putString(key, value)
            is Set<*> -> putStringSet(key, value.map { it.toString() }.toSet())
            else -> error("$key: ${value::class.simpleName}")
        }
    }

    companion object {
        private val DIR = File("src/test/resources/board")

        // a recording is a few minutes' typing at most; the corpus stays small enough to read in a diff
        private const val MAX_BYTES = 64 * 1024L
        private const val MAX_CORPUS = 1024 * 1024L

        // past a held key's repeat and a popup's fade, so nothing is still to come
        private const val SETTLE_MS = 1_000L
        private const val MAX_TASKS = 10_000
        private const val BACKSPACE = "SymAction sym=65288 "
        private const val KEY_DOWN = "edit key down "
        private const val DELETE_KEY = "edit key 67 meta=0"

        /**
         * The device's edits (and ends) that differ here, each with what is written here instead: the engine here
         * lacks the text pack's data, not the keys decided otherwise (their actions match). Every other edit of these
         * recordings is held to the device's like any other's.
         */
        private val OTHER_WORDS = mapOf(
            // the sentence model ranks 世界 first for shijie; the tables alone, 时节
            "taps" to listOf("""edit commit "世界" 1""" to """edit commit "时节" 1""", """end text="你好世界wo" sel=6,6""" to """end text="你好时节wo" sel=6,6"""),
            "cursor-moves" to listOf("""edit commit "世界" 1""" to """edit commit "时节" 1""", """end text="你好世界" sel=4,4""" to """end text="你好时节" sel=4,4"""),
            // the sentence model again
            "swipes" to listOf("""edit commit "为" 1""" to """edit commit "位" 1""", """end text="1为" sel=2,2""" to """end text="1位" sel=2,2"""),
            // the glide's data is in the text pack: no words here, only the space after
            "glide" to listOf("""edit commit "鸟世界" 1""" to """edit commit " " 1""", """end text="鸟世界" sel=3,3""" to """end text=" " sel=1,1"""),
        )

        // what the test tasks build (compileEngineData, compileEngineTables), without the text pack's data: `packs`
        // tells only the app that the pack is in. A checkout that also made the sentence models or English's data
        // would read other words than the golden's, so they are left out, and OTHER_WORDS's edits differ from the device
        private val roots = File("build/generated").listFiles().orEmpty().filter { it.name !in setOf("engine-models", "engine-english") }

        private fun blob(path: String) = roots.map { File(it, path) }.firstOrNull { it.isFile }
            ?.let { f -> RandomAccessFile(f, "r").use { it.channel.map(FileChannel.MapMode.READ_ONLY, 0, it.length()) } }
            ?: throw FileNotFoundException("$path not in build/generated: run ./gradlew :app:compileEngineData first")

        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun corpus(): List<Array<Any>> =
            DIR.listFiles().orEmpty().filter { it.extension == "board" }.map { arrayOf<Any>(it.nameWithoutExtension) }.sortedBy { it[0] as String }
    }
}
