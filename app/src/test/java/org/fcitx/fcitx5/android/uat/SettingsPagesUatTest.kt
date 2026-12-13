/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.view.View
import android.widget.EditText
import androidx.appcompat.app.AlertDialog
import com.google.android.material.floatingactionbutton.FloatingActionButton
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class SettingsPagesUatTest : SettingsPageUat() {

    private fun entry(name: String) = InputMethodEntry(name, name, "", name, "zh_CN")

    @Test
    @Uat("SET-03")
    fun theInputMethodsListed() {
        api.availableIme = arrayOf(entry(InputMethodCatalog.PINYIN), entry(InputMethodCatalog.ENGLISH), entry(InputMethodCatalog.WUBI))
        api.enabledIme = arrayOf(entry(InputMethodCatalog.PINYIN), entry(InputMethodCatalog.ENGLISH))
        open(SettingsRoute.InputMethodList)
        until("listed") { "Pinyin" in shown() }
        val rows = shown().filter { it in listOf("Pinyin", "English", "Wubi") }
        assertEquals(listOf("Pinyin", "English"), rows)
    }

    @Test
    @Uat("SET-12")
    fun addingAnInputMethodOffersNoNineKeysAndWubiFirst() {
        val all = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH, "engine-erbi", "engine-cangjie", InputMethodCatalog.WUBI, "engine-ziranma", InputMethodCatalog.SHUANGPIN, "engine-wubipinyin", InputMethodCatalog.STROKE)
        api.availableIme = all.map(::entry).toTypedArray()
        api.enabledIme = arrayOf(entry(InputMethodCatalog.PINYIN), entry(InputMethodCatalog.ENGLISH))
        open(SettingsRoute.InputMethodList)
        until("listed") { "Pinyin" in shown() }
        KeyboardHarness.all(activity.window.decorView).filterIsInstance<FloatingActionButton>().single().performClick()
        idle()
        val list = dialog().listView
        // each a name over a line saying what it is
        val items = (0 until list.adapter.count).map { list.adapter.getItem(it).toString().substringBefore('\n') }
        assertEquals(7, items.size)
        assertEquals("Wubi", items.first())
        assertEquals(activity.getString(R.string.im_stroke), items.last())
        assertTrue(items.toString(), items.none { "9" in it })
        list.performItemClick(list.getChildAt(0), 0, 0)
        idle()
        until("added") { "Wubi" in shown() }
        until("saved") { api.calls.any { it.startsWith("setEnabledIme") } }
        assertTrue(api.calls.toString(), api.calls.last { it.startsWith("setEnabledIme") }.endsWith("${InputMethodCatalog.WUBI})"))
    }

    private fun card(digit: Char): View = KeyboardHarness.all(activity.window.decorView)
        .first { it.isShown && it.contentDescription?.toString()?.endsWith(digit.toString()) == true && it.hasOnClickListeners() }

    private fun editKey(digit: Char, typed: String?, button: Int = AlertDialog.BUTTON_POSITIVE) {
        card(digit).performClick()
        idle()
        val d = dialog()
        if (typed != null) KeyboardHarness.all(d.window!!.decorView).filterIsInstance<EditText>().single().setText(typed)
        if (button == AlertDialog.BUTTON_NEUTRAL) assertEquals(activity.getString(R.string.reset_this_key), d.getButton(button).text.toString())
        d.getButton(button).performClick()
        idle()
    }

    @Test
    @Uat("T9-13")
    fun nineKeysLettersEdited() {
        val letters = AppPrefs.getInstance().keyboard.t9Letters
        try {
            open(SettingsRoute.T9Letters)
            editKey('7', "prs")
            editKey('3', "")
            KeyboardHarness(im = KeyboardHarness.PINYIN, keyboards = KeyboardHarness.NINE_KEYS).use { h ->
                h.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH)
                h.api.enabledIme = h.api.availableIme
                h.start()
                val seven = h.longPressed('7')
                assertTrue(seven.toString(), seven.containsAll(listOf("7", "p", "r", "s")) && "q" !in seven && "Q" !in seven)
                var rows = emptySet<Int>()
                val three = h.longPressed('3') {
                    rows = listOf("+", "-").map { t -> popupChoices().last { it.text == t }.cell.top }.toSet()
                }
                assertTrue(three.toString(), three.containsAll(listOf("+", "-", "D", "3", "d")))
                assertEquals(1, rows.size)
            }
        } finally {
            letters.setValue(letters.defaultValue)
        }
    }

    @Test
    @Uat("T9-29")
    fun nineKeysLongPressesEdited() {
        val lists = AppPrefs.getInstance().internal.keyLists
        try {
            open(SettingsRoute.PopupOverrides)
            clickable(view(s(R.string.shortcut_page_nine))).performClick()
            idle()
            fun nine(digit: Char) = KeyboardHarness.all(activity.window.decorView)
                .first { it.isShown && it.contentDescription?.toString()?.substringBefore(',') == "$digit" && it.hasOnClickListeners() }
            nine('1').performClick()
            idle()
            dialog().apply {
                KeyboardHarness.all(window!!.decorView).filterIsInstance<EditText>().first().setText("， 。")
                getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            }
            idle()
            nine('1').performClick()
            idle()
            dialog().apply {
                assertEquals(activity.getString(R.string.reset_this_key), getButton(AlertDialog.BUTTON_NEUTRAL).text.toString())
                dismiss()
            }
            idle()
            val nine = ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS, english = ImKeyboard.NINE_KEYS)
            KeyboardHarness(im = KeyboardHarness.PINYIN, keyboards = nine).use { h ->
                h.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH)
                h.api.enabledIme = h.api.availableIme
                h.start()
                val five = h.longPressed('5')
                assertTrue(five.toString(), "#" in five)
                val one = h.longPressed('1')
                assertTrue(one.toString(), "，" in one && "。" in one)
                // nine keys English's 1: once changed, one list for every input method
                h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
                val english = h.longPressed('1')
                assertTrue(english.toString(), "，" in english && "。" in english)
            }
        } finally {
            lists.setValue(KeyLists.HEADER)
        }
    }

    @Test
    @Uat("T9-63")
    fun anEditedNineKeysLongPressKeepsItsLettersWhenTheyChange() {
        val lists = AppPrefs.getInstance().internal.keyLists
        val letters = AppPrefs.getInstance().keyboard.t9Letters
        try {
            open(SettingsRoute.PopupOverrides)
            clickable(view(s(R.string.shortcut_page_nine))).performClick()
            idle()
            KeyboardHarness.all(activity.window.decorView)
                .first { it.isShown && it.contentDescription?.toString()?.substringBefore(',') == "7" && it.hasOnClickListeners() }
                .performClick()
            idle()
            dialog().apply {
                KeyboardHarness.all(window!!.decorView).filterIsInstance<EditText>().first().setText("①")
                getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            }
            idle()
            open(SettingsRoute.T9Letters)
            editKey('7', "prs")
            editKey('8', "tu")
            val nine = ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS, english = ImKeyboard.NINE_KEYS)
            KeyboardHarness(im = KeyboardHarness.PINYIN, keyboards = nine).use { h ->
                h.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH)
                h.api.enabledIme = h.api.availableIme
                h.start()
                // 7's long press was edited: a whole list kept, its q still there though 7's letters lost it
                val seven = h.longPressed('7')
                assertTrue(seven.toString(), "①" in seven && "q" in seven)
                // 8's never was: it follows its letters, v gone
                val eight = h.longPressed('8')
                assertTrue(eight.toString(), "t" in eight && "v" !in eight && "V" !in eight)
            }
        } finally {
            lists.setValue(KeyLists.HEADER)
            letters.setValue(letters.defaultValue)
        }
    }

    private fun KeyboardHarness.longPressed(digit: Char, shown: KeyboardHarness.() -> Unit = {}): List<String> {
        val key = nineKey(digit.toString())
        val before = texts(inputView).size
        val f = finger(key, at(key))
        advance(700)
        val popup = popupChoices().map { it.text }
        shown()
        f.move(at(key))
        val out = KeyboardHarness.Touch(key.width / 2f, key.height * 3f)
        f.move(out)
        f.up(out)
        check(before > 0)
        return popup
    }

    @Test
    @Uat("MN-22")
    fun thePreviewsBarFollowsTheCandidateSizeOnThePage() {
        val size = ThemeManager.prefs.candidateTextSize
        try {
            st.activity
            st.open(SettingsRoute.Theme)
            st.tab(1)
            fun keys(): Pair<Int, Int> {
                st.tab(1)
                val k = KeyboardHarness.find<TextKeyboard>(st.activity.window.decorView)!!
                val at = IntArray(2).also { k.getLocationInWindow(it) }
                return at[1] to k.height
            }
            val (top, height) = keys()
            size.setValue(28)
            val (bigTop, bigHeight) = keys()
            size.setValue(14)
            val (smallTop, smallHeight) = keys()
            assertTrue("$smallTop < $top < $bigTop", smallTop < top && top < bigTop)
            assertEquals(listOf(height, height), listOf(bigHeight, smallHeight))
        } finally {
            size.setValue(size.defaultValue)
        }
    }
}
