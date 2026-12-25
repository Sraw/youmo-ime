/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.CUSTOM
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.KEYS18
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.Chosen
import org.junit.Assert.assertEquals
import org.junit.Test

class OfferedLayoutsUseTest {

    private val ziranma = ShuangpinScheme.ZIRANMA
    private val g18 = listOf("q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "h", "jk", "l;", "z", "xc", "v", "bn", "m")
    private val k18 = CustomChoice("t1a2-k18", "薄荷 · 18 键", "grouped", "k18", g18)

    @Test
    fun usedByIsWhereItIsOnAndUsableOrInUse() {
        val o = OfferedLayouts.NONE.with(PINYIN, k18.id).with(ENGLISH, k18.id)
        // English cannot type on grouped keys
        assertEquals(listOf(PINYIN), o.usedBy(Chosen(), k18.id, k18, ziranma, RustImKeyboards))
        val inUse = Chosen(shuangpin = CUSTOM, layouts = mapOf(SHUANGPIN to k18.id))
        assertEquals(listOf(PINYIN, SHUANGPIN), o.usedBy(inUse, k18.id, k18, ziranma, RustImKeyboards))
        // one that does not read: only where it is in use
        assertEquals(listOf(SHUANGPIN), o.usedBy(inUse, k18.id, null, ziranma, RustImKeyboards))
    }

    @Test
    @Uat("ST-227", "ST-228")
    fun useForTicksAndAnImportsQuestion() = assertRows(
        "ticked anew is on and used, and one left ticked is not put back on it" to {
            // pinyin left ticked, typed on the 26 keys meanwhile
            val t = OfferedLayouts.NONE.with(PINYIN, k18.id).afterTicks(Chosen(), k18, ziranma, listOf(PINYIN, SHUANGPIN), listOf(PINYIN, SHUANGPIN), ask = false, RustImKeyboards)
            assertEquals(mapOf(SHUANGPIN to CUSTOM), t.keyboards)
            assertEquals(listOf(k18.id), t.offered.of(SHUANGPIN))
            assertEquals(listOf(k18.id), t.offered.of(PINYIN))
        },
        "unticked is off, and back on its base where in use" to {
            val on = OfferedLayouts.NONE.with(PINYIN, k18.id).with(SHUANGPIN, k18.id)
            val inUse = Chosen(pinyin = CUSTOM, layouts = mapOf(PINYIN to k18.id))
            val t = on.afterTicks(inUse, k18, ziranma, listOf(PINYIN, SHUANGPIN), emptyList(), ask = false, RustImKeyboards)
            assertEquals(OfferedLayouts.NONE, t.offered)
            // 双拼 was not on it: left as it is
            assertEquals(mapOf(PINYIN to KEYS18), t.keyboards)
        },
        "groups of its own, which 双拼 takes with every key of its scheme there: on is shown, and turned off" to {
            val own = CustomChoice("my-10", "十键", "grouped", null, listOf("qw", "er", "ty", "ui", "op", "asd", "fgh", "jkl", "zxcv", "bnm"))
            val on = OfferedLayouts.NONE.with(SHUANGPIN, own.id)
            assertEquals(listOf(SHUANGPIN), on.usedBy(Chosen(), own.id, own, ziranma, RustImKeyboards))
            assertEquals(OfferedLayouts.NONE, on.afterTicks(Chosen(), own, ziranma, listOf(SHUANGPIN), emptyList(), ask = false, RustImKeyboards).offered)
        },
        "left ticked on the current one a stale backup left off: stored on" to {
            val inUse = Chosen(pinyin = CUSTOM, layouts = mapOf(PINYIN to k18.id))
            val t = OfferedLayouts.NONE.afterTicks(inUse, k18, ziranma, listOf(PINYIN, SHUANGPIN), listOf(PINYIN), ask = false, RustImKeyboards)
            assertEquals(emptyMap<String, ImKeyboard>(), t.keyboards)
            assertEquals(listOf(k18.id), t.offered.of(PINYIN))
        },
        "an import's question only adds: 先不用 on the same id imported again sends nothing back, turns nothing off" to {
            val inUse = Chosen(pinyin = CUSTOM, shuangpin = CUSTOM, layouts = mapOf(PINYIN to k18.id, SHUANGPIN to k18.id))
            val on = OfferedLayouts.NONE.with(PINYIN, k18.id)
            val none = on.afterTicks(inUse, k18, ziranma, listOf(SHUANGPIN), emptyList(), ask = true, RustImKeyboards)
            assertEquals(on, none.offered)
            assertEquals(emptyMap<String, ImKeyboard>(), none.keyboards)
        },
        "an import's question ticked turns it on and uses it" to {
            val yes = OfferedLayouts.NONE.afterTicks(Chosen(), k18, ziranma, listOf(PINYIN), listOf(PINYIN), ask = true, RustImKeyboards)
            assertEquals(mapOf(PINYIN to CUSTOM), yes.keyboards)
            assertEquals(listOf(k18.id), yes.offered.of(PINYIN))
        },
    )
}
