/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.os.Looper
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.pinyin.g14
import org.fcitx.fcitx5.android.engine.pinyin.nineSp
import org.fcitx.fcitx5.android.engine.shuangpinKeys
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.time.Duration

class LearnedItemsFragmentTest {

    private fun kind(kind: String) = LearnedItemsFragment.kind(Code(kind, "ab"))

    private companion object {
        // a theme's 17 keys (keyboard-scene's k17.xml): the 14 keys' groups and three more, a on two keys
        val OWN_GROUPS = NineKeyLetters.G14.tag().split(',') + listOf("pq rs", "abc", "xyz")
        val OWN = NineKeyLetters.custom(OWN_GROUPS)
    }

    @Test
    @Uat("SP-19")
    fun eachKeyboardsKindIsNamed() {
        assertEquals(R.string.learning_kind_full, kind(Kinds.FULL))
        assertEquals(R.string.learning_kind_handwriting, kind(Kinds.HANDWRITING))
        assertEquals(R.string.learning_kind_shuangpin, kind(Kinds.shuangpin("Ziranma")))
        assertEquals(R.string.learning_kind_nine_keys, kind(Kinds.nineKeys("pinyin")))
        assertEquals(R.string.learning_kind_nine_keys, kind(Kinds.nineKeysMultiTap("pinyin")))
        assertEquals(R.string.learning_kind_table, kind(Kinds.table("wbx")))
        assertEquals(R.string.learning_kind_keys14, kind(Kinds.keys(NineKeyLetters.G14.tag())))
        assertEquals(R.string.learning_kind_shuangpin_keys18, kind(shuangpinKeys("Ziranma", NineKeyLetters.G18.tag())))
        val nine = shuangpinKeys("Xiaohe", NineKeyLetters.NINE_SP.tag())
        assertEquals(R.string.learning_kind_shuangpin_nine, LearnedItemsFragment.kind(Code(nine, nineSp("64"))))
        // a layout's own groups, the same as written: its codes are others
        val same = NineKeyLetters.custom(NineKeyLetters.NINE_SP.tag().split(','))
        assertEquals(R.string.learning_kind_shuangpin_keys_own, LearnedItemsFragment.kind(Code(nine, same.key('m').toString())))
        assertEquals(R.string.learning_kind_keys18, kind(Kinds.keys(NineKeyLetters.G18.tag())))
        assertEquals(R.string.learning_kind_shuangpin_keys14, kind(shuangpinKeys("Ziranma", NineKeyLetters.G14.tag())))
        assertEquals(R.string.learning_kind_shuangpin_keys_own, kind(shuangpinKeys("Xiaohe", OWN.tag())))
        assertEquals(R.string.learning_kind_strokes, kind(Kinds.table(StrokeKeys.BLOCK_TABLE)))
        assertEquals(R.string.learning_kind_keys_own, kind(Kinds.keys(OWN.tag())))
        assertEquals(R.string.keyboard_zhuyin_nine, kind(Kinds.ZHUYIN_NINE))
        assertEquals(R.string.keyboard_zhuyin_full, kind(Kinds.ZHUYIN_DACHEN))
    }

    // grouped codes are shown as the letters on each key; the nine keys' digits stay digits
    @Test
    @Uat("SP-19")
    fun aGroupedKeyboardsKeysAreShownAsTheirLetters() {
        assertEquals("bn ui", LearnedItemsFragment.keys(Code(Kinds.keys(NineKeyLetters.G14.tag()), g14("bn ui"))))
        assertEquals("zx ui ' as bn", LearnedItemsFragment.keys(Code(Kinds.keys(NineKeyLetters.G14.tag()), "${g14("zx")}${g14("ui")}'${g14("as")}${g14("bn")}")))
        assertEquals("64", LearnedItemsFragment.keys(Code(Kinds.nineKeys("pinyin"), "64")))
        // a letter on two keys is each its own
        assertEquals("bn ui as abc", LearnedItemsFragment.keys(Code(Kinds.keys(OWN.tag()), listOf("bn", "ui", "as", "abc").joinToString("") { OWN.codes[OWN_GROUPS.indexOf(it)].toString() })))
        // a tag that is no keyboard (a group not letters): as stored, not misread through another's letters
        assertEquals(g14("bn ui"), LearnedItemsFragment.keys(Code(Kinds.keys("ab,c1"), g14("bn ui"))))
        val g18 = NineKeyLetters.G18
        assertEquals("bn io", LearnedItemsFragment.keys(Code(shuangpinKeys("Ziranma", g18.tag()), "${g18.key('n')}${g18.key('o')}")))
        assertEquals("mno ghi", LearnedItemsFragment.keys(Code(shuangpinKeys("Ziranma", NineKeyLetters.NINE_SP.tag()), nineSp("64"))))
        assertEquals("bn io", LearnedItemsFragment.keys(Code(Kinds.keys(g18.tag()), "${g18.key('n')}${g18.key('o')}")))
        assertEquals("bn ui", LearnedItemsFragment.keys(Code(shuangpinKeys("Ziranma", NineKeyLetters.G14.tag()), g14("bn ui"))))
        assertEquals("一丨丿丶乛", LearnedItemsFragment.keys(Code(Kinds.table(StrokeKeys.BLOCK_TABLE), "hspnz")))
        // 笔画's word picks, a character's strokes each
        assertEquals("丨'丨乛", LearnedItemsFragment.keys(Code(Kinds.table(StrokeKeys.BLOCK_TABLE), "s'sz")))
        // anything else in a strokes block as stored, not the whole list failing
        assertEquals("hx", LearnedItemsFragment.keys(Code(Kinds.table(StrokeKeys.BLOCK_TABLE), "hx")))
        // zhuyin's codes as symbols: 大千's a symbol a key, 注音九键's groups spaced; a tone of an older code as its mark
        val ni = "ㄋㄧ".map { ZhuyinKeys.symbolCode(it) }.joinToString("")
        assertEquals("ㄋㄧ", LearnedItemsFragment.keys(Code(Kinds.ZHUYIN_DACHEN, ni)))
        assertEquals("ㄋㄧˊ", LearnedItemsFragment.keys(Code(Kinds.ZHUYIN_DACHEN, ni + ZhuyinKeys.toneCode(2))))
        val niNine = "ㄋㄧ".map { s -> ZhuyinKeys.groupCode(ZhuyinKeys.GROUP_SYMBOLS.indexOfFirst { s in it }) }.joinToString("")
        assertEquals("ㄇㄋㄜ ㄔㄘㄣㄧ", LearnedItemsFragment.keys(Code(Kinds.ZHUYIN_NINE, niNine)))
        // an initial taken off the bar is its symbol typed as itself
        assertEquals("ㄓ ㄕㄙㄤㄨ ㄖㄥㄩ", LearnedItemsFragment.keys(Code(Kinds.ZHUYIN_NINE, "${ZhuyinKeys.symbolCode('ㄓ')}${ZhuyinKeys.groupCode(8)}${ZhuyinKeys.groupCode(10)}")))
        assertEquals("ㄇㄋㄜ ㄔㄘㄣㄧ ˇ", LearnedItemsFragment.keys(Code(Kinds.ZHUYIN_NINE, niNine + ZhuyinKeys.toneCode(3))))
    }

    // Robolectric for the label's strings, this test alone: the rest stay plain JVM
    @RunWith(RobolectricTestRunner::class)
    class Label {

        // the same keys read other syllables under another scheme
        @Test
        fun aGroupedShuangpinPinNamesItsKeyboardAndScheme() {
            val ctx = RuntimeEnvironment.getApplication()
            fun label(kind: String) = LearnedItemsFragment.label(ctx, Code(kind, "ab"))
            assertEquals("Shuangpin, 18 keys · Ziranma", label(shuangpinKeys("Ziranma", NineKeyLetters.G18.tag())))
            assertEquals("Shuangpin, 9 keys · Xiaohe", LearnedItemsFragment.label(ctx, Code(shuangpinKeys("Xiaohe", NineKeyLetters.NINE_SP.tag()), nineSp("64"))))
            // 0.4's, before it is added again: what was learned under it is kept, and named
            assertEquals("Shuangpin, 18 keys · 紫光", label(shuangpinKeys("Ziguang", NineKeyLetters.G18.tag())))
            assertEquals("Shuangpin · 国标", label(Kinds.shuangpin("GB Standard")))
            assertEquals("Shuangpin, 18 keys", label(shuangpinKeys("Nope", NineKeyLetters.G18.tag())))
            assertTrue(label(Kinds.shuangpin("Ziranma")).startsWith(ctx.getString(R.string.learning_kind_shuangpin) + " · "))
            assertEquals(ctx.getString(R.string.learning_kind_keys14), label(Kinds.keys(NineKeyLetters.G14.tag())))
            assertEquals("Pinyin, own grouped keys", label(Kinds.keys(OWN.tag())))
        }

        @Test
        @Uat("PY-94")
        fun aTablesKeyboardIsNamedAndItsKeysAreLetters() {
            val ctx = RuntimeEnvironment.getApplication()
            fun onKeys(keys: NineKeyLetters) = LearnedItemsFragment.onKeys(ctx, "Wubi 98", Code(Kinds.table("engine-wubi98") + ":" + keys.tag(), ""))
            val nine = NineKeyLetters.custom(NineKeyLetters.STANDARD.tag().split(','))
            assertEquals(
                listOf("18 keys", "14 keys", "9 keys", "Own grouped keys").map { "Wubi 98 · $it" },
                listOf(NineKeyLetters.G18, NineKeyLetters.G14, nine, OWN).map(::onKeys),
            )
            assertEquals("Wubi 98", LearnedItemsFragment.onKeys(ctx, "Wubi 98", Code(Kinds.table("engine-wubi98"), "wqiy")))
            assertEquals("qw qw ui ty", LearnedItemsFragment.keys(Code(Kinds.table("engine-wubi98") + ":" + NineKeyLetters.G14.tag(), g14("qw qw ui ty"))))
            assertEquals("engine-wubi98", Kinds.tableOf(Kinds.table("engine-wubi98") + ":" + NineKeyLetters.G14.tag()))
        }
    }

    // no text pack: the page says import it first, not a blank page
    @RunWith(RobolectricTestRunner::class)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
    class NoPack {

        private val api = FakeHostApi().apply { learned = { LearningResult.Unavailable } }
        private val st = SettingsHarness(api)

        @After
        fun close() {
            st.close()
            TestShelves.use()
        }

        @Test
        fun withoutTheTextPackItSaysImportFirst() {
            phoneStorage()
            TestShelves.use(text = false)
            st.open(SettingsRoute.LearnedItems(LearningOp.Listed.PINS.name))
            val why = st.s(R.string.engine_pack_first)
            until("said", { st.preferences().map { it.title } }, step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }) {
                st.preferences().map { it.title.toString() } == listOf(why)
            }
        }
    }
}
