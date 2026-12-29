/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.view.View
import android.widget.CheckedTextView
import android.widget.TextView
import org.robolectric.shadows.ShadowToast
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.EnglishKeyboard
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.prefs.ShuangpinKeyboard
import org.fcitx.fcitx5.android.data.prefs.TableKeyboard
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustTables
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.TableKeyboard as EngineTable
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.menuPopup
import org.fcitx.fcitx5.android.input.menuTitles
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

/** ⋯'s 键盘: the input method's keyboards, the one in use ticked; one picked is its page's setting. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi", shadows = [HideRecordingShadow::class])
class KeyboardPickerUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness!!

    @get:Rule
    val prefs = PrefsRule()

    // a later test reads it
    private val schemeWas = EngineState.shuangpinScheme

    @After
    fun close() {
        harness?.close()
        EngineState.shuangpinScheme = schemeWas
        EngineState.traditionalIms = null
    }

    private fun s(id: Int) = h.service.getString(id)

    private fun entry(name: String) = InputMethodEntry(name, name, "", name, "zh_CN")

    private fun start(): KeyboardHarness = KeyboardHarness().also {
        harness = it
        it.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, entry(InputMethodCatalog.SHUANGPIN), entry(InputMethodCatalog.WUBI), entry(InputMethodCatalog.STROKE))
        it.api.enabledIme = it.api.availableIme
        it.start()
    }

    private fun switchTo(im: InputMethodEntry) {
        h.api.inputMethodEntryCached = im
        h.emit(HostEvent.InputMethodChanged(im))
    }

    private fun statusArea() {
        if (KeyboardHarness.all(h.inputView).none { h.shown(it) && it.contentDescription == s(R.string.hide_toolbar) }) {
            h.tap(h.described(s(R.string.expand_toolbar)))
            h.after(500)
            h.relayout()
        }
        h.tap(h.described(s(R.string.status_area)))
    }

    private fun button(text: String): View? = KeyboardHarness.all(h.inputView)
        .firstOrNull { h.shown(it) && it is TextView && it.text.toString() == text }
        ?.let { t -> generateSequence(t) { it.parent as? View }.first { it.hasOnClickListeners() } }

    private fun picked(pick: Int? = null): Pair<List<String>, String> {
        statusArea()
        h.tap(button(s(R.string.shortcut_choose_keyboard)) ?: error("no 切键盘 in ${h.texts(h.inputView)}"))
        val shown = h.menuTitles() to ticked()
        if (pick != null) h.menuPick(s(pick))
        return shown
    }

    private fun ticked(): String {
        val list = h.menuPopup()!!.listView!!
        return (0 until list.adapter.count).map { list.adapter.getView(it, null, list) as CheckedTextView }.single { it.isChecked }.text.toString()
    }

    @Test
    @Uat("TB-47", "TBL-135")
    fun eachInputMethodsKeyboardsPickedFromTheStatusArea() {
        val keyboard = AppPrefs.getInstance().keyboard
        prefs.set(keyboard.pinyinKeyboard, PinyinKeyboard.Full)
        prefs.set(keyboard.shuangpinKeyboard, ShuangpinKeyboard.Full)
        prefs.set(keyboard.englishKeyboard, EnglishKeyboard.Full)
        start()
        val pinyinKeyboards = listOf(R.string.pinyin_keyboard_full, R.string.keyboard_18, R.string.pinyin_keyboard_14, R.string.keyboard_nine, R.string.keyboard_zhuyin_nine, R.string.keyboard_zhuyin_full).map(::s)
        assertEquals(pinyinKeyboards to s(R.string.pinyin_keyboard_full), picked(R.string.keyboard_nine))
        assertEquals(PinyinKeyboard.NineKeys, keyboard.pinyinKeyboard.getValue())
        assertTrue(h.texts().toString(), "重输" in h.texts())
        assertEquals(pinyinKeyboards to s(R.string.keyboard_nine), picked())
        h.start()
        EngineState.traditionalIms = setOf(InputMethodCatalog.PINYIN)
        picked(R.string.keyboard_zhuyin_nine)
        assertEquals(PinyinKeyboard.ZhuyinNine, keyboard.pinyinKeyboard.getValue())
        assertFalse(AppPrefs.getInstance().internal.zhuyinTraditionalTold.getValue())
        EngineState.traditionalIms = null
        h.start()
        picked(R.string.keyboard_nine)
        h.start()
        picked(R.string.keyboard_zhuyin_nine)
        assertEquals(PinyinKeyboard.ZhuyinNine, keyboard.pinyinKeyboard.getValue())
        assertFalse(AppPrefs.getInstance().internal.zhuyinTraditionalTold.getValue())
        EngineState.traditionalIms = emptySet()
        h.start()
        assertEquals(pinyinKeyboards to s(R.string.keyboard_zhuyin_nine), picked(R.string.keyboard_zhuyin_full))
        assertEquals(PinyinKeyboard.ZhuyinFull, keyboard.pinyinKeyboard.getValue())
        assertTrue(AppPrefs.getInstance().internal.zhuyinTraditionalTold.getValue())
        assertTrue(h.texts().toString(), "ㄅ" in h.texts())
        // on the keyboard, or a toast while ⋯ still covered it
        h.idle()
        val notice = h.notice()?.let { n -> KeyboardHarness.all(n.contentView).filterIsInstance<TextView>().map { it.text.toString() }.toList() }.orEmpty() +
            listOfNotNull(ShadowToast.getTextOfLatestToast())
        assertTrue("$notice", s(R.string.zhuyin_traditional_hint) in notice)
        h.start()
        switchTo(KeyboardHarness.ENGLISH)
        val two = listOf(R.string.pinyin_keyboard_full, R.string.keyboard_nine).map(::s)
        assertEquals(two to s(R.string.pinyin_keyboard_full), picked(R.string.keyboard_nine))
        assertEquals(EnglishKeyboard.NineKeys, keyboard.englishKeyboard.getValue())
        assertEquals(PinyinKeyboard.ZhuyinFull, keyboard.pinyinKeyboard.getValue())
        h.start()
        // 双拼 under 微软: no 14 keys (its ; is ing)
        EngineState.shuangpinScheme = ShuangpinScheme.MICROSOFT
        switchTo(entry(InputMethodCatalog.SHUANGPIN))
        val three = listOf(R.string.pinyin_keyboard_full, R.string.keyboard_18, R.string.keyboard_nine).map(::s)
        assertEquals(three to s(R.string.pinyin_keyboard_full), picked(R.string.keyboard_18))
        assertEquals(ShuangpinKeyboard.Keys18, keyboard.shuangpinKeyboard.getValue())
        h.start()
        switchTo(entry(InputMethodCatalog.WUBI))
        // each table's own
        val four = listOf(R.string.pinyin_keyboard_full, R.string.keyboard_18, R.string.pinyin_keyboard_14, R.string.keyboard_nine).map(::s)
        // what the keys show is asked anew as the keyboard changes: names on these, the 26 keys as told of them alone
        h.api.tableOn = { im, board ->
            EngineTable(im, emptySet(), false, if (board != null) KeyLabels.NAMES else KeyLabels.NONE, RustTables.roots(im), lookUpKey = board != null, board = board)
        }
        fun shows() = listOf("WE", "人月", "QW", "重输", "拼").filter { it in h.texts() }
        assertEquals(four to s(R.string.pinyin_keyboard_full), picked(R.string.keyboard_18))
        assertEquals(listOf("WE", "人月", "拼"), shows())
        picked(R.string.pinyin_keyboard_14)
        assertEquals(listOf("QW", "拼"), shows())
        picked(R.string.keyboard_nine)
        assertEquals(listOf("重输", "拼"), shows())
        picked(R.string.pinyin_keyboard_full)
        assertEquals(emptyList<String>(), shows())
        assertTrue("q" in h.texts())
        picked(R.string.keyboard_18)
        assertEquals(TableKeyboard.Keys18, keyboard.imKeyboards().let { TableKeyboard.of(it.of(InputMethodCatalog.WUBI)) })
    }

    @Test
    @Uat("TB-43")
    fun theKeyboardButtonOnTheBarIsThePanelsPicker() {
        val keyboard = AppPrefs.getInstance().keyboard
        prefs.set(keyboard.pinyinKeyboard, PinyinKeyboard.Full)
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "undo,|,keyboard,hide")
        start()
        h.tap(h.described(s(R.string.shortcut_choose_keyboard)))
        val pinyinKeyboards = listOf(R.string.pinyin_keyboard_full, R.string.keyboard_18, R.string.pinyin_keyboard_14, R.string.keyboard_nine, R.string.keyboard_zhuyin_nine, R.string.keyboard_zhuyin_full).map(::s)
        assertEquals(pinyinKeyboards, h.menuTitles())
        assertEquals(s(R.string.pinyin_keyboard_full), ticked())
        assertFalse("the editor keeps the window focus", h.menuPopup()!!.isModal)
        h.menuPick(s(R.string.keyboard_nine))
        assertEquals(PinyinKeyboard.NineKeys, keyboard.pinyinKeyboard.getValue())
        h.start()
        switchTo(entry(InputMethodCatalog.STROKE))
        h.idle()
        h.relayout()
        assertFalse(KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription == s(R.string.shortcut_choose_keyboard) })
    }
}
