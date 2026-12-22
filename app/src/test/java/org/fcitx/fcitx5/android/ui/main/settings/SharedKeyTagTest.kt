/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.graphics.Rect
import android.view.View
import android.widget.ScrollView
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneBoard
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKeyCell
import org.fcitx.fcitx5.android.input.keyboard.forgetTheTestsLayouts
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** 共用 stands wholly under its key's cap, as a function key's name does: never on a cap, whatever the screen and font. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class SharedKeyTagTest : PopupOverridesFragmentTest.EditorDialog() {

    @get:Rule
    val folder = TemporaryFolder()

    private val dirWas = CustomKeyboards.dir
    private val schemeWas = EngineState.shuangpinScheme
    private val dir by lazy { File(folder.root, "layouts").apply { mkdirs() } }
    private val keyboard get() = AppPrefs.getInstance().keyboard

    @Before
    fun theTestsFolder() {
        CustomKeyboards.dir = { dir }
        SceneBoard.forgetScenes()
    }

    @After
    fun asItWas() {
        forgetTheTestsLayouts(dirWas)
        EngineState.shuangpinScheme = schemeWas
        SceneBoard.forgetScenes()
    }

    // built-in [of] under another name: every named key shared with the app's own tab
    private fun copyOf(of: String, name: String, changed: (String) -> String = { it }) {
        val id = "my-$of"
        val text = BuiltInLayouts(st.activity).text(of)!!
            .replaceFirst(Regex("id=\"$of\" name=\"[^\"]*\"( based-on=\"[^\"]*\")?"), "id=\"$id\" name=\"$name\" based-on=\"$of\"")
        File(dir, "$id.xml").writeText(changed(text))
        CustomKeyboards.forget(id)
        assertTrue(CustomKeyboards.choice(id)!!.drawn)
        prefs.set(keyboard.pinyinKeyboard, keyboard.pinyinKeyboard.getValue())
        prefs.set(keyboard.pinyinKeyboardLayout, "")
        keyboard.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, id)
        // both corners at the cap's bottom, where the tag was drawn
        prefs.set(keyboard.swipeDownPosition, KeyMarkPosition.Bottom)
        prefs.set(AppPrefs.getInstance().internal.keyLists, KeyLists.HEADER)
        st.open(SettingsRoute.PopupOverrides)
        click(name)
        (st.page as PopupOverridesFragment).awaitFates()
        st.idle()
    }

    private fun click(name: String) {
        var v: View = views().filterIsInstance<TextView>().first { it.text.toString() == name }
        while (!v.hasOnClickListeners()) v = v.parent as View
        v.performClick()
        st.idle()
    }

    private fun views() = KeyboardHarness.all(st.activity.window.decorView)

    // on the page, past the screen's end too
    private fun at(v: View): Rect = IntArray(2).also(v::getLocationInWindow).let { (x, y) -> Rect(x, y, x + v.width, y + v.height) }

    private fun caps() = views().filterIsInstance<SceneKeyCell>().toList()

    private fun words(tags: List<TextView>) {
        val caps = caps().map(::at)
        assertTrue(caps.all { it.height() > 0 && it.width() > 0 })
        for (tag in tags) {
            val box = at(tag)
            val said = "${tag.text} at $box"
            assertTrue(said, box.height() > 0)
            caps.forEach { assertFalse("$said on the cap at $it", Rect.intersects(it, box)) }
            tags.filter { it !== tag }.map(::at).forEach { assertFalse("$said on another's at $it", Rect.intersects(it, box)) }
            // all of it is there to read
            val line = tag.layout
            assertTrue("$said cut", line.height <= tag.height && (0 until line.lineCount).all { line.getEllipsisCount(it) == 0 && line.getLineWidth(it) <= tag.width })
        }
    }

    private fun tags(): List<TextView> = st.s(R.string.shortcut_shared_tag).let { t -> views().filterIsInstance<TextView>().filter { it.text.toString() == t }.toList() }

    private fun shared(name: String, count: Int) {
        val tags = tags()
        assertEquals(count, tags.size)
        words(tags)
        assertTrue("one line each", tags.all { it.lineCount == 1 })
        // its own key's: right under it, nearer than the next row
        for (tag in tags) {
            val key = tag.parent as View
            val cap = at(KeyboardHarness.all(key).filterIsInstance<SceneKeyCell>().single())
            assertTrue(at(tag).top >= cap.bottom)
            assertTrue(at(tag).bottom <= at(key).bottom)
        }
        // caps with the tag and without keep one size and line
        caps().groupBy { at(it).top }.values.forEach { row -> assertEquals(1, row.map { it.height }.distinct().size) }
        assertEquals(1, caps().map { it.height }.distinct().size)
        shoot(name, tags.last())
    }

    // [last] scrolled in where the screen is short
    private fun shoot(name: String, last: View) {
        views().filterIsInstance<ScrollView>().firstOrNull { s -> KeyboardHarness.all(s).any { it === last } }?.let { s ->
            s.scrollBy(0, maxOf(0, at(last).bottom - at(s).bottom))
        }
        st.capture("SharedKeyTagTest/$name")
    }

    @Test
    @Uat("ST-185")
    fun underEveryKeyOfAnImportedLayout() {
        copyOf("k18", "我的 18 键") {
            it.replace(Regex("<key id=\"r2c4\"[^>]*/>\\s*<key id=\"r2c5\"[^>]*/>"), "<key id=\"hjk\" width=\"fill\" label=\"HJK\" letters=\"hjk\" lean=\"off\" shortcut=\"my-k18/hjk\"/>")
        }
        shared("keys17", 16)
        // HJK's own, in the same row, has none
        assertFalse(st.s(R.string.shortcut_shared_tag) in keyCalled("HJK").contentDescription)
    }

    @Test
    fun underNarrowKeys() {
        copyOf("qwerty", "我的 26 键")
        shared("qwerty", 26)
    }

    @Test
    @Config(qualifiers = "zh-rCN-w320dp-h533dp-port-240dpi", fontScale = 2f)
    fun underNarrowKeysOnTheSmallestScreenInTheLargestFont() {
        copyOf("qwerty", "我的 26 键")
        shared("qwerty_small_font20", 26)
    }

    @Test
    @Config(qualifiers = "en-rUS-w320dp-h533dp-port-240dpi", fontScale = 2f)
    fun aLongerWordUnderNarrowKeys() {
        copyOf("qwerty", "My 26 keys")
        shared("qwerty_small_font20_en", 26)
    }

    @Test
    @Config(qualifiers = "zh-rCN-w851dp-h393dp-land-night-440dpi", fontScale = 1.5f)
    fun onItsSideAtNight() {
        copyOf("k18", "我的 18 键")
        shared("keys18_landscape_night_font15", 18)
    }

    @Test
    fun luan17sOwnTabNamesNoShare() {
        EngineState.shuangpinScheme = ShuangpinScheme.LUAN17
        st.api.enabledIme = arrayOf(InputMethodEntry(InputMethodCatalog.SHUANGPIN, "", "", "", "zh_CN"))
        prefs.set(AppPrefs.getInstance().internal.keyLists, KeyLists.HEADER)
        st.activity
        st.open(SettingsRoute.PopupOverrides)
        click(st.s(R.string.shuangpin_luan17))
        assertEquals(0, tags().size)
    }

    private fun functionNames(): List<TextView> {
        prefs.set(AppPrefs.getInstance().internal.keyLists, KeyLists.HEADER)
        st.activity
        st.open(SettingsRoute.PopupOverrides)
        click(st.s(R.string.shortcut_page_function))
        val names = PopupOverridesFragment.FunctionLabels.values.map(st::s)
        val under = views().filterIsInstance<TextView>().filter { it.text.toString() in names }.toList()
        assertEquals(names.size, under.size)
        words(under)
        return under
    }

    @Test
    fun aFunctionKeysNameUnderIt() {
        functionNames()
    }

    @Test
    @Config(qualifiers = "zh-rCN-w320dp-h533dp-port-240dpi", fontScale = 2f)
    fun aFunctionKeysNameUnderItOnTheSmallestScreenInTheLargestFont() {
        shoot("function_small_font20", functionNames().last())
    }
}
