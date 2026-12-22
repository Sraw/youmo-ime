/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.perf

import android.util.Log
import androidx.test.platform.app.InstrumentationRegistry
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.KeyBoxes
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.junit.Assume.assumeNotNull
import org.junit.Test

/**
 * Time a call of the key-press path's Kotlin takes, beside a call through the policy door to the Rust: ImKeyboards'
 * own twin, and the door's floor (a Rust answer with nothing to work out) for those whose twin has no door. A
 * recorder, not a check: logs `KeyPathCalls` lines and asserts nothing; skips in a connected run without `-e keypath 1`.
 */
class KeyPathCallsTest {

    private var sink = 0

    private inline fun nsPerCall(calls: Int, call: () -> Int): Double {
        repeat(calls / 10) { sink += call() }
        val start = System.nanoTime()
        repeat(calls) { sink += call() }
        return (System.nanoTime() - start).toDouble() / calls
    }

    private fun told(name: String, ns: Double) = Log.i("KeyPathCalls", "%s %.1f ns".format(name, ns))

    @Test
    fun record() {
        assumeNotNull(InstrumentationRegistry.getArguments().getString("keypath"))
        val boxes = KeyBoxes(('a'..'z').associateWith { c -> (c - 'a').toFloat().let { KeyBoxes.Box(it, 0f, it + 1f, 1f) } })
        // the default bar, as a first start stores it
        val bar = ""
        val nine = NineKeyLetters.STANDARD
        // empty where the library did not load: the Rust lines would time nothing
        Log.i("KeyPathCalls", "choices ${ImKeyboards.choices(InputMethodCatalog.PINYIN, ShuangpinScheme.ZIRANMA)} ${RustImKeyboards.choices(InputMethodCatalog.PINYIN, ShuangpinScheme.ZIRANMA)}")
        repeat(3) { round ->
            told("$round Keyboard.letterKey", nsPerCall(1_000_000) { Keyboard.letterKey('k', false) })
            told("$round NineKeyLetters.letters", nsPerCall(1_000_000) { nine.letters('5').length })
            told("$round KeyBoxes.touch", nsPerCall(1_000_000) { if (boxes.touch('k', 10.4f, 0.6f) == null) 0 else 1 })
            told("$round RustBarRules.toolbarShows", nsPerCall(20_000) { if (RustBarRules.toolbarShows(bar, ToolbarButton.Undo)) 1 else 0 })
            told("$round ImKeyboards.choices", nsPerCall(100_000) { ImKeyboards.choices(InputMethodCatalog.PINYIN, ShuangpinScheme.ZIRANMA).size })
            told("$round RustImKeyboards.choices", nsPerCall(20_000) { RustImKeyboards.choices(InputMethodCatalog.PINYIN, ShuangpinScheme.ZIRANMA).size })
            told("$round RustImKeyboards.ownKeyboard (door floor)", nsPerCall(20_000) { if (RustImKeyboards.ownKeyboard(ShuangpinScheme.ZIRANMA)) 1 else 0 })
        }
        Log.i("KeyPathCalls", "done $sink")
    }
}
