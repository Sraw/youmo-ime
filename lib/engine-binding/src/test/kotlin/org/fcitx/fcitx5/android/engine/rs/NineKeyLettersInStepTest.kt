/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.io.File
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.junit.Assert.assertEquals
import org.junit.Test

/** The grouped keyboards' codes go into the learning record, and Kotlin and Rust each write them out: the same in both. */
class NineKeyLettersInStepTest {
    private val rust = File("../engine-rs/core/src/pinyin/nine_keys.rs").readText()

    private fun first(name: String) = Regex("const $name: u16 = 0x([0-9A-F]+);").find(rust)!!.groupValues[1].toInt(16).toChar()

    private fun groups(keyboard: String): List<String> {
        val body = rust.substringAfter("pub fn $keyboard()").substringBefore("\n    }\n")
        return Regex("\"([a-z;]+)\"").findAll(body.substringAfter("&[").substringBefore("]")).map { it.groupValues[1] }.toList()
    }

    // a group's code is its first letter's place after the block's first
    private fun held(kotlin: NineKeyLetters, first: Char, groups: List<String>) {
        assertEquals(groups.map { first + (it[0] - 'a') }.joinToString(""), kotlin.codes)
        for (g in groups) assertEquals(g, kotlin.letters(first + (g[0] - 'a')))
    }

    @Test
    fun the14And18KeysAreRusts() {
        assertEquals(14, groups("g14").size)
        held(NineKeyLetters.G14, first("FIRST_G14_CODE"), groups("g14"))
        assertEquals(18, groups("g18").size)
        held(NineKeyLetters.G18, first("FIRST_PRIVATE_CODE"), groups("g18"))
    }

    @Test
    fun theNineKeysOfShuangpinAreRusts() {
        val standard = Regex("\"([a-z]+)\"").findAll(rust.substringAfter("const STANDARD_KEYS").substringBefore("];")).map { it.groupValues[1] }.toList()
        assertEquals(8, standard.size)
        val first = first("FIRST_NINE_SP_CODE")
        assertEquals((0..8).map { first + it }.joinToString(""), NineKeyLetters.NINE_SP.codes)
        for ((i, letters) in (standard + ";").withIndex()) assertEquals(letters, NineKeyLetters.NINE_SP.letters(first + i))
        assertEquals(first("FIRST_CUSTOM_CODE").code, NineKeyLetters.CUSTOM_BLOCK.first)
    }
}
