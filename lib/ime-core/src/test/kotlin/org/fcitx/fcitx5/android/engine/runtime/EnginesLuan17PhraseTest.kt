/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Custom phrases on 乱序17 (its own 17 keys, each sending one letter, read as full-keyboard 双拼), as [Engines] wires them. */
class EnginesLuan17PhraseTest : EnginesFixture() {

    private val luan17 = EngineSettings(shuangpin = EngineSettings.LUAN17)
    private val time = Regex("\\d{2}:\\d{2}")

    private fun engines(phrases: String, settings: EngineSettings = luan17) =
        Engines(::load, null, additions = { Engines.Additions(phrases, "", { }, dictionary = { null }) }, warmUps = inPlace).also {
            it.settings = settings
        }

    private fun shown(engines: Engines, im: String, keys: String): List<String> {
        engines.onEvent(im, EngineEvent.RESET, 0)
        return engines.type(im, keys).candidates.also { engines.onEvent(im, EngineEvent.RESET, 0) }
    }

    @Uat("WD-72")
    @Test
    fun aPhraseWhoseKeyIsOnTheKeysIsOfferedWhereItsOrderSays() {
        val engines = engines("dz,1=地址\nlxd,1=联系电话\ndzyx,2=地址邮箱\n")
        // D and Zh send d and z; L X D; D Zh Y X
        assertEquals("地址", shown(engines, SHUANGPIN, "dz").first())
        assertEquals("联系电话", shown(engines, SHUANGPIN, "lxd").first())
        assertEquals("地址邮箱", shown(engines, SHUANGPIN, "dzyx")[1])
    }

    @Uat("WD-72")
    @Test
    fun aLetterNoKeySendsIsTypedByTheKeyLabelledWithItsInitial() {
        // NR sends n, JK j, HP h, CF f, MS m, WZ w: their labels' other initials r, k, p, c, s, z are typed on them
        val engines = engines("rq,1=我的日期\nkf,1=咖啡\npyq,1=朋友圈\nzd,1=字典\nwd,2=文档\nsm,1=什么\n")
        assertEquals("我的日期", shown(engines, SHUANGPIN, "nq").first())
        assertEquals("咖啡", shown(engines, SHUANGPIN, "jf").first())
        assertEquals("朋友圈", shown(engines, SHUANGPIN, "hyq").first())
        // WZ D: both keys it reads, each at its order
        assertEquals(listOf("字典", "文档"), shown(engines, SHUANGPIN, "wd").take(2))
        // sh on Sh, s on MS: a key's own letter as before
        assertEquals("什么", shown(engines, SHUANGPIN, "sm").first())
        assertEquals("什么", shown(engines, SHUANGPIN, "mm").first())
    }

    @Uat("WD-72")
    @Test
    fun on26Keys双拼AKeyIsItsLetterAlone() {
        // 自然码's v types zh, yet a phrase key is the letters typed
        val engines = engines("zd,1=字典\n", EngineSettings())
        assertTrue("字典" !in shown(engines, SHUANGPIN, "vd"))
        assertEquals("字典", shown(engines, SHUANGPIN, "zd").first())
    }

    @Uat("WD-72")
    @Test
    fun theBuiltInDatesAreNotOnAny双拼() {
        val engines = engines("")
        assertTrue(shown(engines, PINYIN, "sj").any(time::matches))
        for (keys in listOf("sj", "xq")) {
            val luan = shown(engines, SHUANGPIN, keys)
            assertTrue("$keys: $luan", luan.none(time::matches) && luan.none { it.startsWith("星期") || it.startsWith("周") })
        }
    }

    @Test
    fun noSyllableBarOn乱序17() {
        val engines = engines("dz,1=地址\n")
        engines.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        assertEquals(emptyList<String>(), engines.type(SHUANGPIN, "dz").syllables)
    }
}
