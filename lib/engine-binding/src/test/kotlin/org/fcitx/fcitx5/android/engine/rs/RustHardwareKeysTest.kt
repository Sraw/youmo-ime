/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.hardware.HardwareKeys
import org.fcitx.fcitx5.android.input.hardware.HardwareShortcuts
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.coroutines.startCoroutine
import kotlin.random.Random

/** hardware_door.rs's doors. */
class RustHardwareKeysTest {
    @get:Rule
    val t = Told()

    /** What is posted runs at once or later, as the host's thread gets to it. */
    private class Keyboard : HardwareKeys.Port, HardwareKeys.Host {
        val told = mutableListOf<String>()
        val jobs = ArrayDeque<suspend HardwareKeys.Host.() -> Unit>()
        override var shortcutsOn = true
        override var inTextField = true
        override var current = "pinyin"
        override var previous = ""
        var ims = listOf("pinyin", "keyboard-us")
        override fun post(job: suspend HardwareKeys.Host.() -> Unit) {
            jobs += job
        }
        override suspend fun enabled() = ims
        override suspend fun activate(to: String, from: String, shortcut: HardwareShortcuts.Action) {
            told += "$shortcut $from $to"
            current = to
        }

        fun run() {
            // none suspends
            jobs.removeFirstOrNull()?.startCoroutine(this, Continuation(EmptyCoroutineContext) { it.getOrThrow() })
        }
    }

    private class Driven(
        val down: (HardwareShortcuts.Key, Boolean, Boolean, Boolean, Boolean, Long) -> Boolean,
        val up: (HardwareShortcuts.Key, Long) -> Boolean,
        val started: () -> Unit,
        val changed: (String) -> Unit,
    )

    private fun script(seed: Int, make: (Keyboard) -> Driven): List<String> {
        val random = Random(seed)
        val board = Keyboard()
        val keys = make(board)
        var now = 0L
        repeat(STEPS) {
            now += listOf(10L, 10L, 100L, 250L, 251L).random(random)
            val key = HardwareShortcuts.Key.entries.random(random)
            fun rarely() = random.nextInt(8) == 0
            when (random.nextInt(14)) {
                in 0..4 -> board.told += "${keys.down(key, random.nextBoolean(), random.nextInt(3) == 0, rarely(), rarely(), now)}"
                in 5..8 -> board.told += "${keys.up(key, now)}"
                9 -> board.ims = IMS.shuffled(random).take(random.nextInt(4))
                10 -> {
                    board.shortcutsOn = !rarely()
                    board.inTextField = !rarely()
                }
                11 -> keys.started()
                12 -> keys.changed(IMS.random(random).also { board.current = it })
                else -> repeat(random.nextInt(4)) { board.run() }
            }
            if (random.nextBoolean()) board.run()
        }
        return board.told
    }

    @Test
    fun aHardwareKeyboardsShortcuts() {
        var switched = 0
        for (seed in 1..SEEDS) {
            val told = script(seed) { RustHardwareKeys(it).run { Driven(::down, ::up, ::fieldStarted, ::inputMethodChanged) } }
            t += told
            switched += told.count { ' ' in it }
        }
        assertTrue("$switched switched", switched > SEEDS / 2)
    }

    @Test
    fun openedAgainInEnglishTheChineseOneLastUsed() {
        val board = Keyboard().apply {
            current = "keyboard-us"
            previous = "wubi"
            ims = listOf("keyboard-us", "pinyin", "wubi")
        }
        val keys = RustHardwareKeys(board)
        keys.inputMethodChanged("keyboard-us")
        keys.switchLanguage { board.told += "nowhere" }
        repeat(2) { board.run() }
        assertEquals(listOf("TOGGLE keyboard-us wubi"), board.told)
    }

    @Test
    fun aKeyTaken() {
        val rust = RustTakenKey()
        val random = Random(1)
        repeat(SEEDS * STEPS) {
            val (key, repeat, take) = Triple(random.nextInt(3), random.nextBoolean(), random.nextBoolean())
            if (random.nextInt(3) == 0) {
                t += rust.up(key)
            } else {
                var asked = 0
                t += rust.down(key, repeat) { asked++; take }
                t += asked
            }
        }
    }

    private companion object {
        const val SEEDS = 400
        const val STEPS = 80
        val IMS = listOf("pinyin", "keyboard-us", "wubi", "shuangpin")
    }
}
