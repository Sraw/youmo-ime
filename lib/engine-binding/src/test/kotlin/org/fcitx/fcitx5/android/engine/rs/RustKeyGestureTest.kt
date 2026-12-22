/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.input.keyboard.KeySwipeTouch
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import kotlin.random.Random

/** The touch door as a key is told by it: what, and in which order. */
class RustKeyGestureTest {
    @get:Rule
    val t = Told()

    /** The gesture a [Key] is told by, as its callbacks call back into it. */
    private class Driven(
        val touch: (Int, Float, Float, Int, Long) -> Boolean,
        val tap: (Float, Float) -> Unit,
        val cancel: () -> Unit,
        val wake: (Long) -> Long,
        val places: () -> List<Float>,
        val swipes: KeySwipeTouch.Gesture,
    )

    /** Tells what it is told; [inside] runs in each callback that acts. */
    private class Key(seed: Int) : KeyGesture.Key, KeyGesture.Platform {
        val told = mutableListOf<String>()
        val random = Random(seed)
        lateinit var gesture: Driven
        var now = 1000L
        var wake = KeyGesture.NEVER
        var inside: Key.(String) -> Unit = {}

        fun tell(what: String) {
            told += "$now $what"
        }

        private fun acted(what: String) {
            tell("$what ${gesture.places()}")
            inside(what)
            tell("after $what ${gesture.places()}")
        }

        override val keyWidth = 100
        override val keyHeight = 120
        override var keyEnabled = true
        override val uptimeMs get() = now
        override var longPressDelayMs = 300L
        override fun wakeAt(atMs: Long) {
            wake = atMs
            tell("wakeAt $atMs")
        }
        override fun buzz(longPress: Boolean) = tell("buzz $longPress")
        override fun sound(key: SoundKey, system: SoundKey, own: String?) = tell("sound $key $system")
        override fun showPressed(pressed: Boolean) = tell("pressed $pressed")
        override fun click(): Boolean {
            acted("click")
            return true
        }
        override fun longClick(): Boolean {
            acted("long")
            return random.nextInt(3) > 0
        }
        override fun doubleTap() = acted("double")
        override fun repeat() = acted("repeat")
        override fun onGesture(event: KeyGesture.Event): Boolean? {
            acted("$event")
            return when (random.nextInt(6)) {
                0 -> null
                1 -> true
                else -> false
            }
        }
    }

    private fun driven(key: Key, flags: Int) = RustKeyGesture(key, key, SLOP).run {
        longPressEnabled = flags and 1 != 0
        repeatEnabled = flags and 2 != 0
        swipeEnabled = flags and 4 != 0
        swipeRepeatEnabled = flags and 8 != 0
        doubleTapEnabled = flags and 16 != 0
        longPressFeedbackEnabled = flags and 64 != 0
        crossStepY = if (flags and 128 != 0) 30f else 0f
        longPressNow = { flags and 256 != 0 }
        holdBegan = { key.tell("began") }
        Driven(::onTouch, ::tap, ::cancelGestures, ::wake, { listOf(clickAt, clickDown, fellAt, fellDown, touchPointer.toFloat()) }, this)
    }

    // what a key's action may do to its own gesture: another touch, a keyboard taken away, a setting changed
    private fun Key.meddle() {
        if (random.nextInt(4) != 0) return
        val was = inside
        inside = {}
        val x = random.nextInt(-40, 140).toFloat()
        val y = random.nextInt(-40, 160).toFloat()
        when (random.nextInt(6)) {
            0 -> gesture.cancel()
            1 -> gesture.tap(x, y)
            2 -> gesture.swipes.swipeEnabled = !gesture.swipes.swipeEnabled
            3 -> keyEnabled = !keyEnabled
            else -> tell("inside ${gesture.touch(random.nextInt(4), x, y, random.nextInt(3), now)}")
        }
        inside = was
    }

    private fun run(seed: Int): List<String> {
        val key = Key(seed)
        val script = Random(seed * 31 + 7)
        key.gesture = driven(key, script.nextInt(512))
        key.gesture.swipes.apply {
            axisLock = script.nextBoolean()
            swipeThresholdX = script.nextInt(10, 60).toFloat()
            cancelDistanceKeys = if (script.nextBoolean()) 1f else 0f
            swipesOff = { key.now % 3 == 0L }
        }
        key.inside = { meddle() }
        repeat(60) {
            key.now += script.nextInt(0, 120)
            while (key.wake <= key.now) key.wake = key.gesture.wake(maxOf(key.wake, key.now)).also { key.tell("next $it") }
            if (script.nextInt(12) == 0) key.keyEnabled = true
            val action = listOf(0, 1, 2, 2, 2, 2, 3, 5)[script.nextInt(8)]
            val x = script.nextInt(-60, 160).toFloat()
            val y = script.nextInt(-60, 180).toFloat()
            key.tell("$action ${key.gesture.touch(action, x, y, script.nextInt(3), key.now)}")
        }
        return key.told
    }

    @Test
    fun `random touches, their callbacks coming back into the gesture, tell the key what they did`() {
        val told = (1..SEEDS).flatMap(::run)
        told.forEach { t += it }
        // the scripts do reach them
        for (what in listOf("click", "long", "double", "repeat", "inside")) assertTrue(what, told.any { " $what " in it })
    }

    @Test
    fun `a call from a callback that only shows runs as the touch ends`() {
        val told = mutableListOf<String>()
        lateinit var gesture: RustKeyGesture
        val platform = Key(1)
        val key = object : KeyGesture.Key by platform {
            override fun showPressed(pressed: Boolean) {
                told += "pressed $pressed"
                if (pressed) gesture.cancelGestures()
            }
            override fun onGesture(event: KeyGesture.Event): Boolean? {
                told += "${event.type}"
                return null
            }
        }
        gesture = RustKeyGesture(key, platform, SLOP)
        assertTrue(gesture.onTouch(KeyGesture.ACTION_DOWN, 5f, 5f, 0, 0))
        assertEquals(listOf("pressed true", "Down", "pressed false"), told)
    }

    @Test
    fun `a press tells the platform the key's own sound with its class`() {
        val told = mutableListOf<String?>()
        val platform = Key(1)
        val sounds = object : KeyGesture.Platform by platform {
            override fun sound(key: SoundKey, system: SoundKey, own: String?) {
                told += listOf("$key", own)
            }
        }
        val gesture = RustKeyGesture(platform, sounds, SLOP)
        platform.gesture = Driven(gesture::onTouch, gesture::tap, gesture::cancelGestures, gesture::wake, { emptyList() }, gesture)
        for (own in listOf("a.wav", null)) {
            gesture.ownSound = own
            gesture.onTouch(KeyGesture.ACTION_DOWN, 5f, 5f, 0, 0)
            gesture.onTouch(KeyGesture.ACTION_UP, 5f, 5f, 0, 10)
        }
        assertEquals(listOf("LETTER", "a.wav", "LETTER", null), told)
    }

    @Test
    fun `what a click throws is thrown on, the next touch as any`() {
        val key = Key(1)
        val gesture = RustKeyGesture(key, key, SLOP)
        key.gesture = Driven(gesture::onTouch, gesture::tap, gesture::cancelGestures, gesture::wake, { emptyList() }, gesture)
        key.inside = { if (it == "click") throw IllegalArgumentException("the click's") }
        repeat(2) {
            gesture.onTouch(KeyGesture.ACTION_DOWN, 5f, 5f, 0, 0)
            assertThrows("the click's", IllegalArgumentException::class.java) { gesture.onTouch(KeyGesture.ACTION_UP, 5f, 5f, 0, 10) }
            assertTrue(gesture.clickAt.isNaN())
        }
    }

    @Test
    fun `a panic is told and thrown with its place`() {
        val key = Key(1)
        val gesture = RustKeyGesture(key, key, SLOP)
        key.gesture = Driven(gesture::onTouch, gesture::tap, gesture::cancelGestures, gesture::wake, { emptyList() }, gesture)
        gesture.onTouch(KeyGesture.ACTION_DOWN, 5f, 5f, 0, 0)
        var told = 0
        TouchLibrary.onPanic = { told++ }
        try {
            val thrown = assertThrows(IllegalStateException::class.java) { gesture.placeOf(-1) }
            assertTrue("${thrown.message}", thrown.message!!.let { "no place -1" in it && "touch_door.rs:" in it })
        } finally {
            TouchLibrary.onPanic = {}
        }
        assertEquals(1, told)
        assertTrue(gesture.onTouch(KeyGesture.ACTION_UP, 5f, 5f, 0, 10))
    }

    @Test
    fun `a gesture let go of inside its own click is not freed under it`() {
        var clicks = 0
        repeat(200) {
            val platform = Key(1)
            var gesture: RustKeyGesture? = null
            val key = object : KeyGesture.Key by platform {
                override fun onGesture(event: KeyGesture.Event): Boolean? = null
                override fun click(): Boolean {
                    gesture = null
                    if (it % 50 == 0) System.gc()
                    clicks++
                    return true
                }
            }
            gesture = RustKeyGesture(key, platform, SLOP)
            gesture!!.onTouch(KeyGesture.ACTION_DOWN, 5f, 5f, 0, 0)
            gesture!!.onTouch(KeyGesture.ACTION_UP, 5f, 5f, 0, 10)
        }
        assertEquals(200, clicks)
    }

    @Test
    fun `the threshold across asked at each down counts a swipe across, one there and back told swiped`() {
        val platform = Key(1)
        val events = mutableListOf<KeyGesture.Event>()
        val key = object : KeyGesture.Key by platform {
            override fun onGesture(event: KeyGesture.Event): Boolean? = null.also { events += event }
        }
        val gesture = RustKeyGesture(key, platform, SLOP)
        platform.gesture = Driven(gesture::onTouch, gesture::tap, gesture::cancelGestures, gesture::wake, { emptyList() }, gesture)
        gesture.swipeEnabled = true
        gesture.swipeThresholdX = 800f
        var across = Float.NaN
        gesture.across = { across }
        fun there(back: Boolean): KeyGesture.Event {
            events.clear()
            gesture.onTouch(KeyGesture.ACTION_DOWN, 20f, 60f, 0, 0)
            gesture.onTouch(KeyGesture.ACTION_MOVE, 70f, 60f, 0, 5)
            if (back) gesture.onTouch(KeyGesture.ACTION_MOVE, 20f, 60f, 0, 8)
            gesture.onTouch(KeyGesture.ACTION_UP, if (back) 20f else 70f, 60f, 0, 10)
            return events.last()
        }
        assertEquals("none: the threshold set stands", 0, there(back = false).totalX)
        across = 24f
        assertEquals(2, there(back = false).totalX)
        val back = there(back = true)
        assertEquals(0 to true, back.totalX to back.swipedX)
        assertFalse(back.swipedY)
    }

    private companion object {
        const val SLOP = 8f
        const val SEEDS = 600
    }
}
