/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CANGJIE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.STROKE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.guide.GuideFeature.EVERYONE
import org.fcitx.fcitx5.android.guide.GuideFeature.PINYIN_CHAIZI
import org.fcitx.fcitx5.android.guide.GuideFeature.PINYIN_CHAIZI_KEYS
import org.fcitx.fcitx5.android.guide.GuideFeature.SHUANGPIN_CHAIZI
import org.fcitx.fcitx5.android.guide.GuideFeature.STROKE_FILTER
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Each row as docs/pinyin.md has the feature typed (笔画筛选, 拆字, 双拼拆字). */
class GuideFeatureTest {

    private val xiaohe = ShuangpinScheme.XIAOHE

    /** [im] typed on [keyboard]; [custom] the user's layout where it is [ImKeyboard.CUSTOM]. */
    private fun GuideFeature.availableTo(im: String, keyboard: ImKeyboard, scheme: ShuangpinScheme, custom: CustomChoice? = null): Boolean {
        val chosen = ImKeyboards.Chosen(
            pinyin = if (im == PINYIN) keyboard else ImKeyboard.FULL,
            shuangpin = if (im == SHUANGPIN) keyboard else ImKeyboard.FULL,
            layouts = custom?.let { mapOf(ImKeyboards.slot(im) to it.id) }.orEmpty(),
            customs = custom?.let { mapOf(it.id to it) }.orEmpty(),
        )
        return availableTo(im, chosen, scheme)
    }

    @Test
    fun strokeFilterIsPinyinsAndShuangpins() = assertRows(
        "pinyin on any keyboard" to {
            assertTrue(STROKE_FILTER.availableTo(PINYIN, ImKeyboard.FULL, xiaohe))
            assertTrue(STROKE_FILTER.availableTo(PINYIN, ImKeyboard.NINE_KEYS, xiaohe))
        },
        "双拼" to { assertTrue(STROKE_FILTER.availableTo(SHUANGPIN, ImKeyboard.FULL, xiaohe)) },
        "not a table, 笔画 nor English" to {
            assertFalse(STROKE_FILTER.availableTo(WUBI, ImKeyboard.FULL, xiaohe))
            assertFalse(STROKE_FILTER.availableTo(STROKE, ImKeyboard.FULL, xiaohe))
            assertFalse(STROKE_FILTER.availableTo(ENGLISH, ImKeyboard.FULL, xiaohe))
        },
    )

    @Test
    fun pinyinChaiziOnlyWhereLettersAreTypedOneByOne() = assertRows(
        "the full keyboard" to { assertTrue(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.FULL, xiaohe)) },
        "not the nine, 14 or 18 keys" to {
            assertFalse(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.NINE_KEYS, xiaohe))
            assertFalse(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.KEYS14, xiaohe))
            assertFalse(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.KEYS18, xiaohe))
        },
        "not zhuyin: typed in its own codes, no u" to {
            assertFalse(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.ZHUYIN_NINE, xiaohe))
            assertFalse(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.ZHUYIN_FULL, xiaohe))
        },
        "a user's layout of letters, the full keyboard under it" to {
            assertTrue(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.CUSTOM, xiaohe, CustomChoice("mine", "Mine", "letters", null)))
        },
        "a user's nine keys or grouped keys" to {
            assertFalse(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.CUSTOM, xiaohe, CustomChoice("n", "N", "nine", "nine")))
            assertFalse(PINYIN_CHAIZI.availableTo(PINYIN, ImKeyboard.CUSTOM, xiaohe, CustomChoice("g", "G", "grouped", "k14")))
        },
        "not 双拼" to { assertFalse(PINYIN_CHAIZI.availableTo(SHUANGPIN, ImKeyboard.FULL, xiaohe)) },
    )

    @Test
    fun pinyinChaiziOnGroupedKeysWhereTheyAre() = assertRows(
        "the nine, 14 and 18 keys" to {
            for (k in listOf(ImKeyboard.NINE_KEYS, ImKeyboard.KEYS14, ImKeyboard.KEYS18)) assertTrue(k.name, PINYIN_CHAIZI_KEYS.availableTo(PINYIN, k, xiaohe))
        },
        "a user's grouped keys" to {
            assertTrue(PINYIN_CHAIZI_KEYS.availableTo(PINYIN, ImKeyboard.CUSTOM, xiaohe, CustomChoice("g", "G", "grouped", "k14")))
        },
        "not the full keyboard, zhuyin nor 双拼" to {
            assertFalse(PINYIN_CHAIZI_KEYS.availableTo(PINYIN, ImKeyboard.FULL, xiaohe))
            assertFalse(PINYIN_CHAIZI_KEYS.availableTo(PINYIN, ImKeyboard.ZHUYIN_NINE, xiaohe))
            assertFalse(PINYIN_CHAIZI_KEYS.availableTo(PINYIN, ImKeyboard.ZHUYIN_FULL, xiaohe))
            assertFalse(PINYIN_CHAIZI_KEYS.availableTo(SHUANGPIN, ImKeyboard.KEYS18, xiaohe))
        },
    )

    @Test
    fun shuangpinChaiziOnEveryKeyboardUnderEveryScheme() = assertRows(
        "自然码, 微软, 小鹤, 首道 on the full keyboard" to {
            for (s in listOf(ShuangpinScheme.ZIRANMA, ShuangpinScheme.MICROSOFT, ShuangpinScheme.XIAOHE, ShuangpinScheme.SHOUDAO)) {
                assertTrue(s.toString(), SHUANGPIN_CHAIZI.availableTo(SHUANGPIN, ImKeyboard.FULL, s))
            }
        },
        "乱序17: its D key's U" to {
            assertTrue(SHUANGPIN_CHAIZI.availableTo(SHUANGPIN, ImKeyboard.FULL, ShuangpinScheme.LUAN17))
        },
        "the 18, 14 and nine keys" to {
            assertTrue(SHUANGPIN_CHAIZI.availableTo(SHUANGPIN, ImKeyboard.KEYS18, xiaohe))
            assertTrue(SHUANGPIN_CHAIZI.availableTo(SHUANGPIN, ImKeyboard.KEYS14, xiaohe))
            assertTrue(SHUANGPIN_CHAIZI.availableTo(SHUANGPIN, ImKeyboard.NINE_KEYS, xiaohe))
        },
        "not pinyin" to { assertFalse(SHUANGPIN_CHAIZI.availableTo(PINYIN, ImKeyboard.FULL, xiaohe)) },
    )

    @Test
    fun oneInputMethodInUseThatHasItIsEnough() {
        val wubiOnly = Uses(listOf(WUBI, ENGLISH))
        assertTrue(EVERYONE.availableTo(wubiOnly))
        assertTrue(EVERYONE.availableTo(Uses(emptyList())))
        assertFalse(SHUANGPIN_CHAIZI.availableTo(wubiOnly))
        assertTrue(SHUANGPIN_CHAIZI.availableTo(Uses(listOf(WUBI, SHUANGPIN))))
        assertTrue(SHUANGPIN_CHAIZI.availableTo(Uses(listOf(SHUANGPIN), scheme = ShuangpinScheme.LUAN17)))
        assertFalse(PINYIN_CHAIZI.availableTo(Uses(listOf(PINYIN, CANGJIE), ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS))))
        assertTrue(PINYIN_CHAIZI_KEYS.availableTo(Uses(listOf(PINYIN, CANGJIE), ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS))))
    }

    @Test
    fun theChaiziPageIsPinyinsWhereItHasIt() {
        val chaizi = GuidePage("chaizi", PINYIN_CHAIZI, orElse = GuidePage("chaizi_keys", PINYIN_CHAIZI_KEYS, orElse = GuidePage("chaizi_sp", SHUANGPIN_CHAIZI)))
        val both = Uses(listOf(SHUANGPIN, PINYIN))
        assertEquals("chaizi", chaizi.shownTo(both)?.id)
        assertEquals("chaizi_keys", chaizi.shownTo(Uses(listOf(PINYIN, SHUANGPIN), ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS)))?.id)
        assertEquals("chaizi_sp", chaizi.shownTo(Uses(listOf(PINYIN, SHUANGPIN), ImKeyboards.Chosen(pinyin = ImKeyboard.ZHUYIN_NINE)))?.id)
        assertNull(chaizi.shownTo(Uses(listOf(WUBI))))
        assertEquals(listOf("chaizi", "chaizi_keys", "chaizi_sp"), chaizi.ids)
    }

    @Test
    @Uat("GD-12")
    fun anIntroKeepsOnlyItsPagesForTheUser() {
        val intro = Intro("0.7.0", listOf(GuidePage("long_phrase"), GuidePage("sp_chaizi", SHUANGPIN_CHAIZI)))
        assertEquals(listOf("long_phrase"), intro.shownTo(Uses(listOf(WUBI))).pages.map { it.id })
        assertEquals(listOf("long_phrase", "sp_chaizi"), intro.shownTo(Uses(listOf(SHUANGPIN))).pages.map { it.id })
    }
}
