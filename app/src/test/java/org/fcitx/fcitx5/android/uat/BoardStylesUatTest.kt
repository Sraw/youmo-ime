/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.prefs.TableKeyboard
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.SplitDock
import org.fcitx.fcitx5.android.input.keyboard.WideSideKeyboard
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.forgetTheTestsLayouts
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** 每个键盘单独设置 on a phone on its side, 横屏键盘样式 普通. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w851dp-h393dp-land-440dpi")
class BoardStylesUatTest {

    private val keys get() = AppPrefs.getInstance().keyboard

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness ?: KeyboardHarness(im = KeyboardHarness.PINYIN).also { harness = it }

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val folder = TemporaryFolder()

    private val dir by lazy { File(folder.root, "layouts").apply { mkdirs() } }
    private val dirWas = CustomKeyboards.dir

    @Before
    fun aGeneralStyleOfNormal() {
        CustomKeyboards.dir = { dir }
        TestStyles.set(KeyboardStyle.NORMAL)
        TestStyles.set(KeyboardStyle.NORMAL, landscape = true)
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Left)
    }

    @After
    fun close() {
        harness?.close()
        ThemeManager.prefs.boardStyles.setValue("")
        TestStyles.clear()
        keys.pinyinKeyboard.setValue(keys.pinyinKeyboard.defaultValue)
        keys.pinyinKeyboardLayout.setValue("")
        forgetTheTestsLayouts(dirWas)
    }

    private fun own(board: String, splits: Boolean) = KeyboardStyles.setOwn(landscape = true, board, splits)

    private fun nine(edit: (String) -> String) = mine("nine", edit)

    private fun mine(base: String, edit: (String) -> String): CustomChoice {
        val text = BuiltInLayouts(RuntimeEnvironment.getApplication()).text(base)!!
        File(dir, "my-$base.xml").writeText(edit(text.replaceFirst("id=\"$base\"", "id=\"my-$base\" based-on=\"$base\"")))
        CustomKeyboards.forget("my-$base")
        return CustomKeyboards.choice("my-$base")!!
    }

    private fun board(): Rect = h.box(h.board)

    private val width get() = h.keyboard.width

    private fun full() = board().let { it.left < width * 0.1 && it.right > width * 0.9 }

    private fun side() = KeyboardHarness.all(h.inputView).filterIsInstance<WideSideKeyboard>().firstOrNull { h.shown(it) }

    private fun switch(im: InputMethodEntry) {
        h.api.inputMethodEntryCached = im
        h.emit(HostEvent.InputMethodChanged(im))
        h.idle()
    }

    private fun sent() = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }

    @Test
    @Uat("LS-84")
    fun theNineKeysSplitAloneAndEnglishFillsTheWidthInTheSameView() {
        own("nine", true)
        keys.pinyinKeyboard.setValue(PinyinKeyboard.NineKeys)
        h.start()
        val view = h.inputView
        assertFalse(full())
        assertEquals(WideSideKeyboard.PAD, side()?.layout)
        switch(KeyboardHarness.ENGLISH)
        assertSame("a change of keyboard makes no new view", view, h.inputView)
        // pressed at once: no layout waited for
        h.tap(h.key("g"))
        assertEquals(1, sent().size)
        assertTrue("${board()} in $width", full())
        assertNull(side())
        assertEquals("whole", 1, h.keysLabelled("g").size)
        switch(KeyboardHarness.PINYIN)
        assertSame(view, h.inputView)
        assertFalse(full())
        assertNotNull(side())
    }

    @Test
    @Uat("LS-84")
    fun aBoardOfItsOwnNormalFillsTheWidthWhileTheRestSplit() {
        TestStyles.set(KeyboardStyle.SPLIT, landscape = true)
        own("nine", false)
        keys.pinyinKeyboard.setValue(PinyinKeyboard.NineKeys)
        h.start()
        assertTrue(full())
        switch(KeyboardHarness.ENGLISH)
        assertEquals("in halves", 2, h.keysLabelled("g").size)
    }

    @Test
    @Uat("LS-85")
    fun thePanelsGoWithTheLetterKeyboard() {
        own("nine", true)
        keys.pinyinKeyboard.setValue(PinyinKeyboard.NineKeys)
        h.start()
        h.tap(h.key("123"))
        assertFalse("the nine keys' numbers beside", full())
        h.tap(h.keyNamed("back"))
        switch(KeyboardHarness.ENGLISH)
        h.tap(h.keyNamed("numbers"))
        assertTrue("the 26 keys' across", full())
    }

    @Test
    @Uat("LS-86")
    fun oneHandedHoldsForEveryBoardAndGivesEachItsOwnBack() {
        own("nine", true)
        keys.pinyinKeyboard.setValue(PinyinKeyboard.NineKeys)
        h.start()
        KeyboardStyles.set(h.service, landscape = true, KeyboardStyle.ONE_HANDED)
        h.idle()
        assertNull("no side area one-handed", side())
        assertFalse(full())
        KeyboardStyles.oneHandedOff(KeyboardArea.screen(h.service))
        h.idle()
        assertNotNull(side())
    }

    @Test
    @Uat("LS-87")
    fun aUsersNineKeysSplitWhileTheTwentySixStayFull() {
        val mine = nine { it }
        own(mine.id, true)
        keys.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        h.start()
        assertFalse(full())
        assertNotNull(side())
        switch(KeyboardHarness.ENGLISH)
        assertTrue(full())
    }

    @Test
    @Uat("LS-87")
    fun aUsersNeverTakesItsBasesOwn() {
        val mine = nine { it }
        own("nine", true)
        keys.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        h.start()
        assertTrue(full())
    }

    @Test
    @Uat("LS-87")
    fun aLayoutThatDoesNotSplitFillsTheWidth() {
        val mine = nine { it.replaceFirst("based-on=\"nine\"", "based-on=\"nine\" on-split=\"none\"") }
        TestStyles.set(KeyboardStyle.SPLIT, landscape = true)
        keys.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        h.start()
        assertTrue(full())
        assertNull(side())
    }

    /** A table on 18, 14 and nine keys goes by those keys' own style, on the 26 keys by theirs. */
    @Test
    @Uat("LS-84")
    fun aTablesKeysGoByTheirBoardsOwn() {
        TestStyles.set(KeyboardStyle.NORMAL, landscape = true)
        listOf("k18", "k14", "nine").forEach { own(it, true) }
        h.start()
        try {
            val split = listOf(TableKeyboard.Full, TableKeyboard.Keys18, TableKeyboard.Keys14, TableKeyboard.NineKeys).map {
                keys.setImKeyboard(InputMethodCatalog.WUBI, it.keyboard)
                switch(KeyboardHarness.PINYIN)
                switch(KeyboardHarness.PINYIN.copy(uniqueName = InputMethodCatalog.WUBI))
                h.start()
                !full() && side() != null
            }
            assertEquals(listOf(false, true, true, true), split)
        } finally {
            keys.setImKeyboard(InputMethodCatalog.WUBI, ImKeyboard.FULL)
        }
    }

    @Test
    @Uat("LS-87")
    fun groupedKeysThatSplitAreInHalves() {
        // its first row a letter a key, as halves are of 9 or 10 keys
        val ten = "qwertyuiop".toList().joinToString("", "<row split=\"halves\">", "</row>") { "<key id=\"one-$it\" width=\"10\" label=\"{group:$it}\" letters=\"$it\"/>" }
        val mine = mine("k14") {
            it.replaceFirst("based-on=\"k14\"", "based-on=\"k14\" on-split=\"split\"").replaceFirst(Regex("<row>.*?</row>", RegexOption.DOT_MATCHES_ALL), ten)
        }
        assertTrue("${CustomKeyboards.problems(mine.id)}", mine.drawn)
        TestStyles.set(KeyboardStyle.SPLIT, landscape = true)
        keys.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        h.start()
        assertTrue(full())
        assertNull(side())
        val between = h.keyNamed("one-y").bounds.left - h.keyNamed("one-t").bounds.right
        assertTrue("$between of $width", between > width * 0.1)
    }

    @Test
    @Uat("LS-87")
    fun aLayoutNotReadGoesByItsBasesOwn() {
        val mine = nine { it.replace("send=\"4\" shortcut=\"t9/4\"", "send=\"lang\" shortcut=\"t9/4\"") }
        assertFalse(mine.drawn)
        own("nine", true)
        own(mine.id, false)
        keys.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        h.start()
        assertFalse(full())
        assertNotNull(side())
    }

    @Test
    @Uat("LS-84")
    fun theOtherPanelsAreOfferedForOneBoardsSplit() {
        assertFalse(KeyboardStyles.splitDockOffered(RuntimeEnvironment.getApplication()))
        own("nine", true)
        assertTrue(KeyboardStyles.splitDockOffered(RuntimeEnvironment.getApplication()))
    }

    @Test
    @Uat("LS-88")
    fun aLayoutDeletedOffersNothingAndItsChoiceIsThereWhenImportedAgain() {
        val offered = { KeyboardStyles.splitDockOffered(RuntimeEnvironment.getApplication()) }
        val mine = nine { it }
        own(mine.id, true)
        assertTrue(offered())
        nine { it.replaceFirst("based-on=\"nine\"", "based-on=\"nine\" on-split=\"none\"") }
        assertFalse("it says it does not split", offered())
        nine { it }
        assertTrue(offered())
        File(dir, "my-nine.xml").delete()
        assertFalse(offered())
        own("nine", false)
        assertFalse(offered())
        nine { it }
        assertEquals(true, KeyboardStyles.own(landscape = true, mine.id))
        assertTrue(offered())
    }
}
