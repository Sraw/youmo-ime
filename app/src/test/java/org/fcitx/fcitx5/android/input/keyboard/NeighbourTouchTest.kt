/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.core.keyboardOn
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.SlipCost
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.pinyin.nineSpCode
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.LayoutSource
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import org.fcitx.fcitx5.android.until as waitUntil

/** A typing key's tap carries where it fell and the keys around it; a click no touch made (TalkBack) carries none. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class NeighbourTouchTest {

    @get:Rule
    val prefs = PrefsRule()

    private var h: KeyboardHarness? = null
    private var host: KotlinHost? = null
    private var home: File? = null

    @After
    fun close() {
        EngineState.shuangpinScheme = ShuangpinScheme.XIAOHE
        h?.close()
        host?.stop()
        home?.deleteRecursively()
    }

    private fun KeyboardHarness.tapOff(k: ShownKey, dx: Float, dy: Float = 0f) {
        val dp = service.resources.displayMetrics.density
        touch(k, at(k, dx = dx * k.width / dp, dy = dy * k.height / dp))
    }

    private fun near(t: Touch) = t.near.map { it.char }.toSet()

    @Test
    fun aLetterTappedGoesWithWhereItFellAndTheLettersAroundIt() {
        val h = KeyboardHarness().also { h = it }.start()
        h.tapOff(h.keyNamed("g"), -0.4f, 0.2f)
        val (key, touch) = h.api.touches.single()
        assertEquals("g", key)
        assertEquals(-0.4f, touch.dx, 0.03f)
        assertEquals(0.2f, touch.dy, 0.03f)
        assertEquals(setOf('f', 'h', 't', 'y', 'v'), near(touch))
        assertTrue(touch.near('f')!!.nx < 0f && touch.near('t')!!.ny < 0f)
        h.tap(h.keyNamed("g"))
        assertEquals(1, h.api.touches.size)
    }

    // an own layout's wide letter: the keys around it where that layout drew them, and an edge tap reads the narrow
    // neighbour no likelier than the key hit (cost at most 0)
    @Test
    fun aWideLetterOfAnOwnLayoutHasItsNeighboursWhereTheyAreDrawn() {
        val builtIn = SceneLayouts.source
        SceneLayouts.source = { ctx ->
            val own = BuiltInLayouts(ctx)
            object : LayoutSource {
                override val key = "wide-g"

                override fun text(id: String) =
                    own.text(id)?.let { if (id == "qwerty") it.replace("<key id=\"g\" ", "<key id=\"g\" width=\"2\" ") else it }
            }
        }
        try {
            val h = KeyboardHarness().also { h = it }.start()
            val g = h.keyNamed("g")
            assertEquals(2f, g.width.toFloat() / h.keyNamed("h").width, 0.05f)
            h.tapOff(g, 0.45f)
            val touch = h.api.touches.single().second
            // h's middle is 1.5 keys from g's, g two keys wide: 0.75 of g, and half its width
            val right = touch.near('h')!!
            assertEquals(0.75f, right.nx, 0.03f)
            assertEquals(0.5f, right.nw, 0.03f)
            assertEquals(-0.75f, touch.near('f')!!.nx, 0.03f)
            assertTrue(SlipCost().of(touch, right, legal = false) <= 0f)
        } finally {
            SceneLayouts.source = builtIn
        }
    }

    // 微软 双拼 types ing on `;`: l's neighbour, its tap with its place
    @Test
    fun microsoftsSemicolonIsATypingKey() {
        EngineState.shuangpinScheme = ShuangpinScheme.MICROSOFT
        val shuangpin = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN")
        val h = KeyboardHarness(im = shuangpin).also { h = it }.start()
        h.idle()
        h.relayout()
        h.tapOff(h.keyNamed("l"), 0.4f)
        assertTrue(';' in near(h.api.touches.single().second))
        h.tapOff(h.keyNamed("semicolon"), -0.4f)
        val (key, touch) = h.api.touches.last()
        assertEquals(2, h.api.touches.size)
        assertTrue(key, ';' in key)
        assertTrue('l' in near(touch))
    }

    // rolled off toward the next key, its place is where it came down: the 14 键's half the finger meant
    @Test
    @Uat("KB-140")
    fun aTapRolledOffItsKeyGoesWithWhereItCameDown() {
        val shuangpin = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN")
        for ((what, made) in listOf(
            "全键盘 g" to { KeyboardHarness() to "g" },
            "14 键" to { KeyboardHarness(im = shuangpin, keyboards = ImKeyboards.Chosen(shuangpin = ImKeyboard.KEYS14)) to "r3c3" },
        )) {
            val (harness, id) = made()
            val h = harness.also { h = it }.start()
            h.idle()
            h.relayout()
            val k = h.keyNamed(id)
            val dp = h.service.resources.displayMetrics.density
            val across = k.width / dp
            h.touch(k, h.at(k, dx = 0.3f * across), h.at(k, dx = 0.6f * across, ms = 16), h.at(k, dx = 0.9f * across, ms = 16))
            val (key, touch) = h.api.touches.single()
            assertEquals(what, 0.3f, touch.dx, 0.03f)
            assertTrue("$what $key", touch.near.isNotEmpty())
            h.close()
            this.h = null
        }
    }

    @Test
    @Uat("T9-66")
    fun theNineKeysDigitsGoWithTheirPlaceButNotOneNorZero() {
        val h = KeyboardHarness(keyboards = KeyboardHarness.NINE_KEYS).also { h = it }.start()
        h.tapOff(h.keyNamed("5"), 0.3f)
        val touch = h.api.touches.single().second
        assertEquals(setOf('2', '4', '6', '8'), near(touch))
        assertTrue(touch.near('6')!!.nx > 0f)
        h.tapOff(h.keyNamed("1"), 0.3f)
        h.tapOff(h.keyNamed("0"), 0.3f)
        assertEquals(1, h.api.touches.size)
    }

    @Test
    @Uat("EN-31")
    fun englishsNineKeysDigitsGoWithTheirPlace() {
        val h = KeyboardHarness(im = KeyboardHarness.ENGLISH, keyboards = ImKeyboards.Chosen(english = ImKeyboard.NINE_KEYS))
            .also { h = it }.start()
        h.tapOff(h.keyNamed("5"), 0.3f)
        val (key, touch) = h.api.touches.single()
        assertTrue(key, key.startsWith("sym="))
        assertEquals(0.3f, touch.dx, 0.03f)
        assertEquals(setOf('2', '4', '6', '8'), near(touch))
    }

    // the keys around are the codes the engine reads (Keyboard.keyedChar): pinyin's 18 keys' were once cut to another character
    @Test
    @Uat("PY-142", "SP-48", "SP-49")
    fun aGroupKeysTapGoesWithTheGroupsAroundItAsTheEngineReadsThem() {
        val shuangpin = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN")
        val made = listOf(
            Triple("拼音 18", KeyboardHarness.PINYIN, ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS18)) to NineKeyLetters.G18,
            Triple("双拼 18", shuangpin, ImKeyboards.Chosen(shuangpin = ImKeyboard.KEYS18)) to NineKeyLetters.G18,
            Triple("双拼 14", shuangpin, ImKeyboards.Chosen(shuangpin = ImKeyboard.KEYS14)) to NineKeyLetters.G14,
        )
        for ((board, letters) in made) {
            val (what, im, keyboards) = board
            val h = KeyboardHarness(im = im, keyboards = keyboards).also { h = it }.start()
            h.idle()
            h.relayout()
            h.tapOff(h.keyNamed(if (letters == NineKeyLetters.G18) "r3c4" else "r3c3"), 0.45f)
            val touch = h.api.touches.single().second
            assertTrue("$what ${touch.near}", touch.near(letters.key('m'))!!.nx > 0f)
            assertTrue("$what ${touch.near}", touch.near.all { it.char in letters.codes })
            h.close()
            this.h = null
        }
    }

    @Test
    @Uat("SP-50")
    fun shuangpinsNineKeysDigitsGoWithTheirCodesAround() {
        val shuangpin = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN")
        val h = KeyboardHarness(im = shuangpin, keyboards = ImKeyboards.Chosen(shuangpin = ImKeyboard.NINE_KEYS)).also { h = it }.start()
        h.idle()
        h.relayout()
        h.tapOff(h.keyNamed("5"), 0.3f)
        val touch = h.api.touches.single().second
        assertEquals("2468".map(::nineSpCode).toSet(), near(touch))
        h.tapOff(h.keyNamed("1"), 0.3f)
        assertEquals(1, h.api.touches.size)
    }

    // 大千: a tone key's tap has none, nor is a tone key among the keys around
    @Test
    @Uat("PY-150")
    fun dachensSymbolKeysGoWithTheSymbolKeysAround() {
        prefs.set(AppPrefs.getInstance().internal.zhuyinTraditionalTold, true)
        val dachen = KeyboardHarness(keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.ZHUYIN_FULL)).also { h = it }.start()
        dachen.idle()
        dachen.relayout()
        dachen.tapOff(dachen.keyNamed("2"), 0.3f)
        val d = dachen.api.touches.single().second
        assertTrue("${d.near}", d.near(ZhuyinKeys.symbolCode('ㄅ'))!!.nx < 0f)
        assertTrue("${d.near}", d.near.all { it.char in ZhuyinKeys.DACHEN.codes })
        dachen.tapOff(dachen.keyNamed("3"), 0.3f)
        assertEquals(1, dachen.api.touches.size)
    }

    @Test
    @Uat("PY-151")
    fun zhuyinsNineGroupKeysGoWithTheGroupKeysAround() {
        prefs.set(AppPrefs.getInstance().internal.zhuyinTraditionalTold, true)
        val nine = KeyboardHarness(keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.ZHUYIN_NINE)).also { h = it }.start()
        nine.idle()
        nine.relayout()
        nine.tapOff(nine.keyNamed("r2c2"), 0.3f)
        val groups = (0 until ZhuyinKeys.GROUPS).map(ZhuyinKeys::groupCode)
        val t = nine.api.touches.single().second
        assertTrue("${t.near}", t.near(ZhuyinKeys.groupCode(4))!!.nx > 0f)
        assertTrue("${t.near}", t.near.all { it.char in groups })
        nine.tapOff(nine.keyNamed("r1c1"), 0.3f)
        assertEquals(1, nine.api.touches.size)
        assertTrue(nine.api.calls.toString(), nine.api.calls.count { it.startsWith("sendKey(") } >= 2)
    }

    @Test
    @Uat("PY-137")
    fun theHostHandsTheTouchToTheEngineWithTheKey() {
        val dir = File(appContext.filesDir, "neighbour-touch").apply { deleteRecursively() }.also { home = it }
        val fcitx = startedHost(TinyEngine(dir)).also { host = it }
        val h = keyboardOn(fcitx).also { h = it }.start()
        // ha, then p tapped on the side given: toward o it is hao
        fun shown(p: Float): List<String> {
            for (c in "ha") h.tap(h.keyNamed("$c"))
            h.tapOff(h.keyNamed("p"), p)
            waitUntil("hap typed", { "${fcitx.inputPanelCached.preedit}" }, step = { h.idle() }) { fcitx.inputPanelCached.preedit.toString().count(Char::isLetter) == 3 }
            val words = fcitx.candidatesCached.candidates.map { it.text }
            h.service.postFcitxJob { reset(true) }
            waitUntil("nothing typed", step = { h.idle() }) { fcitx.inputPanelCached.preedit.isEmpty() }
            return words
        }
        val (left, right) = shown(-0.45f) to shown(0.45f)
        assertEquals("$left $right", "好", left.first())
        assertFalse("$right", "好" in right)
    }
}
