/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.GestureType
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.keyboard.KeySwipeTouch
import org.fcitx.fcitx5.android.input.keyboard.LongPopup
import org.fcitx.fcitx5.android.input.keyboard.SpaceCursor
import org.fcitx.fcitx5.android.input.keyboard.SwipeFirst
import org.fcitx.fcitx5.android.input.keyboard.SwipeKey
import org.fcitx.fcitx5.android.input.keys.LiveText
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.util.Calendar
import java.util.GregorianCalendar
import kotlin.random.Random

/** [RustKeySwipes]: what touches tell the keyboard, and in which order. */
class RustKeySwipesTest {
    @get:Rule
    val t = Told()

    /** contract: swipe_door.rs' constants, by name, which mutation of this code does not see. */
    @Test
    fun theFlagsAreSwipeDoorsOwn() {
        val door = java.io.File("../engine-rs/ffi/src/swipe_door.rs").readText()
        val numbers = Regex("""const (\w+): \w+ = (-?\d+)(?: << (\d+))?;""").findAll(door).associate { m ->
            val (name, n, shift) = m.destructured
            name to (n.toInt() shl (shift.toIntOrNull() ?: 0))
        }
        val chars = Regex("""const (\w+): char = '\\u\{(\w+)\}';""").findAll(door).associate { m ->
            m.groupValues[1] to m.groupValues[2].toInt(16)
        }
        val rust = numbers + chars
        val kotlin = RustKeySwipes::class.java.declaredFields
            .filter { java.lang.reflect.Modifier.isStatic(it.modifiers) && it.name.all { c -> c.isUpperCase() || c.isDigit() || c == '_' } }
            .mapNotNull { f -> f.isAccessible = true; f.get(null).let { if (it is Char) it.code else it as? Int }?.let { f.name to it } }.toMap()
        val shared = kotlin.keys intersect rust.keys
        assertTrue(shared.toString(), shared.containsAll(listOf("WAYS_SHIFT", "PASSWORD", "TAP_GONE", "ACT_RUN", "SHOWS_WAY_SHIFT", "FIELD", "RECORD")))
        shared.forEach { name -> assertEquals(name, rust[name], kotlin[name]) }
        // four ways from the shift, below the password's bit
        assertEquals(RustKeySwipes.PASSWORD, 1 shl (RustKeySwipes.WAYS_SHIFT + RustKeySwipes.WAYS))
    }

    /**
     * A key made while a touch is inside the door still takes its swipes: the typing guard, asked at a down, looks over
     * the keys shown, and a scene makes a key's handle as it is first asked for. Refused, the key kept no swipe at all.
     */
    @Test
    fun aKeyAttachedInsideATouchTakesItsSwipes() {
        val board = Board(Random(1))
        lateinit var swipes: RustKeySwipes<First>
        val inside = Gesture()
        var taken: Boolean? = null
        swipes = RustKeySwipes(SwipeThresholds(24f, 800f, 10f, 28f), ::calendar, board::slotsText, board, guarded = {
            if (taken == null) taken = swipes.attach(inside, DEFS[0])
            false
        })
        assertTrue(swipes.attach(Gesture(), DEFS[0]))
        swipes.touched(board.keys[0], KeyGesture.Event(GestureType.Down, false, 10f, 10f, 0, 0, 0, 0), swipes.Held(), board.keys[0].popup)
        val outside = Gesture().also { swipes.attach(it, DEFS[0]) }
        assertEquals(true, taken)
        assertEquals(outside.toString(), inside.toString())
    }

    private class First(override val kind: SwipeFirst.Kind, val name: String) : SwipeFirst {
        override fun preview(alternative: String) = "$name $alternative"
    }

    /** The swipes a [Board] is told by; a key by its place in [Board.keys]. */
    private class Driven(
        val began: (KeyRef) -> Unit,
        val touched: (Int, KeyGesture.Event) -> Boolean,
        val bubble: (Int, KeyGesture.Event) -> Unit,
        val lifted: (Int, KeyGesture.Event) -> Unit,
        val ownWays: (SwipeKey?) -> KeySwipe.Ways,
        val attach: (KeySwipeTouch.Gesture, SwipeKey) -> Boolean,
    )

    private class Gesture : KeySwipeTouch.Gesture {
        override var swipeEnabled = false
        override var swipeThresholdX = 24f
        override var swipeThresholdY = 24f
        override var axisLock = false
        override var cancelDistanceKeys = 0f
        override var swipesOff = { false }
        override fun toString() = "$swipeEnabled $swipeThresholdX $swipeThresholdY $axisLock $cancelDistanceKeys ${swipesOff()}"
    }

    /** Tells what it is told; what a swipe runs may send another touch. */
    private inner class Board(private val random: Random) : KeySwipeTouch.Port {
        val told = mutableListOf<String>()
        lateinit var swipes: Driven
        var slotsText = ""
        var nested = false

        override var inPasswordField = false
        override val slots get() = SwipeSlots.parse(slotsText)
        override var ways = KeySwipe.Ways(up = true, down = true)

        fun tell(what: String) {
            told += what
        }

        private fun acted(what: String, key: Int = -1) {
            tell(what)
            if (nested || random.nextInt(3) != 0) return
            nested = true
            val other = random.nextInt(KEYS)
            // the key itself is cancelled or pressed again, never swiped, from inside its own
            val type = if (other == key || key < 0) listOf(GestureType.Down, GestureType.Up).random(random) else GestureType.entries.random(random)
            send(other, event(random, type))
            nested = false
        }

        fun send(key: Int, event: KeyGesture.Event) {
            tell("$key ${event.type} ${swipes.touched(key, event)} ${keys[key].popup.shown}")
            when (event.type) {
                GestureType.Down -> Unit
                GestureType.Move -> swipes.bubble(key, event)
                GestureType.Up -> swipes.lifted(key, event)
            }
        }

        override fun lines(steps: Int) = SpaceCursor.vertical(steps, multiLine = true, composing = false)
        override fun swipeSelect(steps: Int, lines: List<SpaceCursor.Line>) = acted("select $steps $lines")
        override fun beginSwipeSelect() = acted("begin")
        override fun endSwipeSelect() = acted("end")
        override fun runShortcut(shortcut: KeyShortcut) = acted("run $shortcut")
        override fun commandLabel(command: KeyCommand) = "<${command.key}>"
        override fun previewUpdate(key: KeyRef, content: String, words: Boolean, shown: Boolean, live: LiveText?) = tell("preview $key $content $words $shown")
        override fun dismiss(key: KeyRef) = tell("dismiss $key")
        override fun popupChangeFocus(key: KeyRef, x: Float, y: Float) = tell("focus $key $x $y")
        override fun popupTrigger(key: KeyRef, cancelled: Boolean): Boolean {
            val triggered = random.nextBoolean()
            acted("trigger $key $cancelled")
            return triggered
        }

        val keys = List(KEYS) { Key(it) }

        inner class Key(private val place: Int) : KeySwipeTouch.Target<First> {
            val popup = LongPopup()

            // two made of one key, as a keyboard remade has them
            override val ref = KeyRef("k${place % REFS}", copy = place == 1)
            override var key = made()
            var kind = SwipeFirst.Kind.Output
            private var asked = 0
            override var placed = true

            fun made() = DEFS[place % REFS].let { SwipeKey(it.shortcut, it.ownSwipe, it.bothWays) }

            // told by its number alone: when in the touch it is asked is no one's to see
            override fun first() = First(kind, "first${++asked}")
            override fun buzz() = tell("buzz")
            override fun click() = acted("click", place)
            override fun showBubble(content: String) = tell("bubble $content")
            private fun opens(what: String): Boolean {
                val opens = random.nextInt(4) > 0
                acted(what, place)
                return opens
            }
            override fun showEditMenu(password: Boolean, down: Boolean) = opens("edit menu $password $down")
            override fun showInputMethodMenu(down: Boolean) = opens("method menu $down")
            override fun typeFirst(first: First) = acted("type ${first.name} ${first.kind}", place)
        }
    }

    private fun event(random: Random, type: GestureType): KeyGesture.Event {
        val total = random.nextInt(-2, 3)
        return KeyGesture.Event(
            type, random.nextInt(6) == 0, random.nextInt(200).toFloat(), random.nextInt(200).toFloat(),
            0, if (random.nextInt(3) > 0) total else random.nextInt(-1, 2), 0, total,
            cancelled = random.nextInt(6) == 0, swipedY = random.nextBoolean(), tapGone = random.nextInt(4) == 0, lastFinger = random.nextBoolean(),
        )
    }

    private fun driven(board: Board) = RustKeySwipes<First>(SwipeThresholds(24f, 800f, 10f, 28f), ::calendar, board::slotsText, board).run {
        val held = board.keys.map { Held() }
        Driven(
            ::began,
            { k, e -> touched(board.keys[k], e, held[k], board.keys[k].popup) },
            { k, e -> bubble(board.keys[k], e, "alt", "own", board.keys[k].popup) },
            { k, e -> bubbleLifted(board.keys[k].ref, e) }, ::ownWays, ::attach,
        )
    }

    private fun slots(random: Random) = DEFS.mapNotNull { it.shortcut }.flatMap { name -> listOf("$name.up", "$name.down") }
        .filter { random.nextInt(4) > 0 }
        .joinToString("\n", "@1\t${listOf("first-up", "first-down").random(random)}\n") { "$it\t${SLOTS.random(random)}" }

    private fun run(seed: Int): List<String> {
        val script = Random(seed)
        val board = Board(Random(seed * 31 + 7))
        board.swipes = driven(board)
        board.slotsText = if (seed % 8 == 0) "" else slots(script)
        for (key in DEFS) Gesture().let { board.tell("${board.swipes.attach(it, key)} $it") }
        var down = 0
        repeat(120) {
            val key = board.keys[down]
            when (script.nextInt(24)) {
                0 -> board.slotsText = slots(script)
                1 -> board.ways = KeySwipe.Ways(script.nextInt(4) > 0, script.nextInt(4) > 0)
                2 -> board.inPasswordField = !board.inPasswordField
                3 -> key.key = key.made()
                4 -> key.popup.shown = true
                5 -> key.kind = SwipeFirst.Kind.entries.random(script)
                6 -> key.placed = script.nextInt(3) > 0
                7 -> board.swipes.began(key.ref)
                8 -> board.tell("${board.swipes.ownWays(key.key)} ${board.swipes.ownWays(null)}")
                9, 10, 11, 12 -> {
                    down = script.nextInt(KEYS)
                    board.send(down, event(script, GestureType.Down))
                }
                13, 14 -> board.send(down, event(script, GestureType.Up))
                else -> board.send(down, event(script, GestureType.Move))
            }
        }
        return board.told
    }

    @Test
    fun `random touches, what they run sending others`() {
        val told = (1..SEEDS).flatMap(::run)
        told.forEach { t += it }
        // the scripts do reach them
        for (what in listOf("click", "type", "run Text", "run Command", "select", "end", "edit menu", "method menu", "trigger", "focus", "bubble")) {
            assertTrue(what, told.any { it.startsWith(what) })
        }
        assertTrue(told.any { it.startsWith("preview") && "2026" in it })
    }

    /**
     * A key's down that never reached the swipes (the key not attached yet at it) leaves the guard unasked: its first
     * move asks it, once for the touch, so the bubble shows no command the guard keeps the lift from running and the lift
     * reads the same answer though the guard has turned since.
     */
    @Test
    fun `a move whose down never came asks the guard, the bubble showing no command it blocks`() {
        val board = Board(Random(1))
        board.slotsText = "@1\tfirst-up\nfull/a.down\tpaste"
        var asked = 0
        // guarded at the first ask only: a second would let the lift paste
        val swipes = RustKeySwipes<First>(
            SwipeThresholds(24f, 800f, 10f, 28f), ::calendar, board::slotsText, board, guarded = { asked++ == 0 },
        )
        val a = board.keys[0]
        swipes.began(a.ref)
        repeat(2) { swipes.bubble(a, KeyGesture.Event(GestureType.Move, false, 10f, 60f, 0, 1, 0, 1), "alt", "own", a.popup) }
        swipes.touched(a, KeyGesture.Event(GestureType.Up, false, 10f, 60f, 0, 1, 0, 1, swipedY = true), swipes.Held(), a.popup)
        assertEquals("while typing: the key itself", List(2) { "preview ${a.ref} own false false" }, board.told.filter { it.startsWith("preview") })
        assertEquals("the guard asked once", 1, asked)
        assertTrue("no paste: ${board.told}", board.told.none { it.startsWith("run") })

        val free = Board(Random(1))
        free.slotsText = board.slotsText
        val unguarded = RustKeySwipes<First>(SwipeThresholds(24f, 800f, 10f, 28f), ::calendar, free::slotsText, free, guarded = { false })
        val b = free.keys[0]
        unguarded.began(b.ref)
        unguarded.bubble(b, KeyGesture.Event(GestureType.Move, false, 10f, 60f, 0, 1, 0, 1), "alt", "own", b.popup)
        assertEquals("not typing: what the lift pastes", listOf("preview ${b.ref} <paste> true false"), free.told.filter { it.startsWith("preview") })
    }

    @Test
    fun `a guarded key gives its editing ways to a stroke, and a swipe down of a command is told`() {
        val board = Board(Random(1))
        board.slotsText = "@1\tfirst-up\nfull/a.up\tchoose_input_method\nfull/a.down\tcopy\nfn/space.down\ttext:hi"
        var guarded = false
        val swipes = RustKeySwipes<First>(SwipeThresholds(24f, 800f, 10f, 28f), ::calendar, board::slotsText, board, guarded = { guarded })
        val a = DEFS[0]
        assertEquals(KeySwipe.Ways(up = true, down = true), swipes.ownWays(a))
        guarded = true
        assertEquals(KeySwipe.Ways(up = true, down = false), swipes.ownWays(a))
        assertTrue(swipes.hasDownCommand(a))
        assertTrue(swipes.hasDownCommand(SwipeKey("space", ownSwipe = false, bothWays = true)))
        board.ways = KeySwipe.Ways(up = true, down = false)
        assertEquals(false, swipes.hasDownCommand(a))
    }

    @Test
    fun `a character key's left and right are its own ways once on, its threshold across set at each down`() {
        val board = Board(Random(1))
        board.slotsText = "@1\tfirst-up\nfull/a.right\ttext:hi\nfn/space.left\ttext:no"
        val swipes = RustKeySwipes<First>(SwipeThresholds(24f, 800f, 10f, 28f), ::calendar, board::slotsText, board, guarded = { false })
        val (a, space) = DEFS[0] to DEFS[1]
        val gesture = Gesture()
        swipes.attach(gesture, a)
        assertEquals(KeySwipe.Ways.None, swipes.ownWays(a))
        assertEquals("left and right off: no swipe across", 800f, gesture.swipeThresholdX)
        board.ways = KeySwipe.Ways(up = true, down = true, right = true)
        assertEquals(KeySwipe.Ways(up = false, down = false, right = true), swipes.ownWays(a))
        assertTrue("the right counts as a swipe down does (只从没有下滑命令的键起笔)", swipes.hasDownCommand(a))
        assertEquals("a function key has none", KeySwipe.Ways.None, swipes.ownWays(space))
        swipes.attach(gesture, a)
        assertEquals(24f, gesture.swipeThresholdX)
    }

    @Test
    fun `a bubble's variables are those of the second it is told in`() {
        val board = Board(Random(1))
        board.slotsText = "@1\tfirst-up\nfull/a.up\tvtext:up \${second}\nfull/a.down\tvtext:\${second}"
        var second = 5
        val swipes = RustKeySwipes<First>(SwipeThresholds(24f, 800f, 10f, 28f), { GregorianCalendar(2026, Calendar.DECEMBER, 16, 23, 16, second) }, board::slotsText, board)
        val a = board.keys[0]
        swipes.began(a.ref)
        fun move(up: Boolean = false) =
            swipes.bubble(a, KeyGesture.Event(GestureType.Move, false, 10f, if (up) -60f else 60f, 0, if (up) -1 else 1, 0, if (up) -1 else 1), "alt", "own", a.popup)
        repeat(2) { move() }
        second = 6
        move()
        // the other way within the same second
        move(up = true)
        assertEquals(listOf("05", "05", "06", "up 06").map { "preview ${a.ref} $it true false" }, board.told.filter { it.startsWith("preview") })
    }

    // a label holding the door's own separators would cut its action short: they are taken out, the action read whole
    @Test
    fun `a label with the door's separators is told whole, those taken out`() {
        val board = Board(Random(1))
        board.slotsText = "@1\tfirst-up\nfull/a.up\ttext:hi\nfull/a.up.label\ta\u001Eb\u001Fc"
        val swipes = RustKeySwipes<First>(SwipeThresholds(24f, 800f, 10f, 28f), ::calendar, board::slotsText, board, guarded = { false })
        assertEquals("abc", swipes.actions(DEFS[0]).single { it.way == SwipeWay.Up }.label)
    }

    private companion object {
        const val SEEDS = 1500
        const val KEYS = 8
        val DEFS = listOf(
            SwipeKey("full/a", ownSwipe = false, bothWays = false),
            SwipeKey("space", ownSwipe = false, bothWays = true),
            SwipeKey("comma", ownSwipe = true, bothWays = false),
            SwipeKey(null, ownSwipe = true, bothWays = false),
            SwipeKey(null, ownSwipe = false, bothWays = false),
            SwipeKey("fn/backspace", ownSwipe = false, bothWays = true),
        )
        val REFS = DEFS.size
        val SLOTS = listOf("none", "first", "text:hi", "text:😀é", "vtext:\$year", "vtext:\$nothing") +
            listOf(KeyCommand.SwipeSelect, KeyCommand.SwipeSelect, KeyCommand.EditMenu, KeyCommand.ChooseInputMethod, KeyCommand.Copy, KeyCommand.Clear).map { it.key }

        fun calendar(): Calendar = GregorianCalendar(2026, 11, 8, 9, 5, 7)
    }
}
