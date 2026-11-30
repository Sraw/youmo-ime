/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import android.widget.TextView
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.RecyclerView
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.tinyEngineSide
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.english.EnglishDataBuilder
import org.fcitx.fcitx5.android.engine.english.EnglishText
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.host.EngineHost
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.input.HostKeyboardRule
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.status.StatusAreaAdapter
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry
import org.fcitx.fcitx5.android.ui.common.DynamicListAdapter
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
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
import java.io.FileNotFoundException
import java.nio.ByteBuffer

/** The toolbar's 单词提示 through a real host on tiny data: English's switch flipped, typing a word or its letters. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class WordHintUatTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule(order = 1)
    val host = HostKeyboardRule(DIR)
    private val h get() = host.h
    private val fcitx get() = host.fcitx

    // a global the next test's keyboard reads before its host says otherwise
    @After
    fun suggestAgain() {
        EngineState.englishSuggestsState.value = true
    }

    private val pinyin = PinyinDataBuilder()
        .unigram("<unk>", -7f, 0f)
        .unigram("你", -2f, 0f)
        .entry("你", intArrayOf(Syllables.id("ni")))
        .build()
        .toByteArray()

    private val english = EnglishDataBuilder()
        .unigram("<unk>", -7f, 0f)
        .unigram(EnglishText.START, -9f, -0.5f)
        .unigram("hello", -1.3f, 0f)
        .build()
        .toByteArray()

    private fun s(id: Int) = h.service.getString(id)

    private fun on(im: String, inputType: Int = InputType.TYPE_CLASS_TEXT, bar: String = "word_hint,undo,|,emoji,hide") {
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, bar)
        host.up({ home ->
            tinyEngineSide(home, { path ->
                when (path) {
                    InputMethodCatalog.PINYIN_DATA -> ByteBuffer.wrap(pinyin)
                    InputMethodCatalog.ENGLISH_DATA -> ByteBuffer.wrap(english)
                    else -> throw FileNotFoundException(path)
                }
            }) { _, engines ->
                // the app's EngineBridge.configure tells the keyboard so; the bare engines do not
                object : EngineHost by engines {
                    override fun settings(settings: EngineSettings) {
                        engines.settings(settings)
                        EngineState.englishSuggestsState.value = settings.englishSuggest
                    }
                }
            }
        })
        h.start(inputType = inputType)
        switchTo(im)
    }

    private fun switchTo(im: String) {
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH))
            activateIme(im)
        }
        host.until(im) { fcitx.inputMethodEntryCached.uniqueName == im }
        host.synced()
        h.relayout()
    }

    private fun expand() {
        // a password field's bar is its number row: nothing to open
        if (KeyboardHarness.all(h.inputView).none { h.shown(it) && it.contentDescription == s(R.string.expand_toolbar) }) return
        if (KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription == s(R.string.hide_toolbar) }) return
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
    }

    private fun button(): ToolButton? = KeyboardHarness.all(h.bar).filterIsInstance<ToolButton>()
        .firstOrNull { h.shown(it) && it.contentDescription in setOf(s(R.string.word_hint_on), s(R.string.word_hint_off)) }

    // English's word is spelled in the field, not the code row
    private fun composing() = fcitx.clientPreeditCached.toString()

    private fun lit(b: ToolButton) = b.iconTint == h.inputView.theme.accentKeyBackgroundColor

    private fun typeLetters(word: String) {
        for (c in word) h.tap(h.keys().first { it.label.equals(c.toString(), ignoreCase = true) })
        host.synced()
    }

    private fun tap() {
        h.tap(button()!!)
        host.synced()
        h.idle()
    }

    private fun stored() = runBlocking { fcitx.imOptions(InputMethodCatalog.ENGLISH) }?.get(EngineSettings.ENGLISH_SUGGEST)

    @Test
    @Uat("TB-87")
    fun aTapTypesLetterByLetterAnotherWordsAgain() {
        on(InputMethodCatalog.ENGLISH)
        expand()
        val b = button()!!
        assertEquals(s(R.string.word_hint_on), b.contentDescription)
        assertTrue(lit(b))
        tap()
        assertEquals("False", stored())
        assertFalse(EngineState.englishSuggests.value)
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.word_hint_off_said) in it) }
        assertEquals("单词提示：关（逐个字母上屏）", s(R.string.word_hint_off_said))
        assertEquals(s(R.string.word_hint_off), button()!!.contentDescription)
        assertFalse(lit(button()!!))
        typeLetters("hello")
        assertEquals("hello", h.field.text.toString())
        assertEquals("", composing())
        // the settings page's switch is the same one, kept on disk
        val conf = File(appContext.filesDir, "$DIR/config/${EngineOptions.PATH}").readText()
        assertTrue(conf, "${EngineSettings.ENGLISH_SUGGEST}=False" in conf)
        tap()
        assertEquals("True", stored())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.word_hint_on) in it) }
        assertEquals(s(R.string.word_hint_on), button()!!.contentDescription)
        assertTrue(lit(button()!!))
        h.tap(h.keyWithId(R.id.button_space)!!)
        typeLetters("hel")
        host.until("hel spelled") { composing() == "hel" }
        assertEquals("hello hel", h.field.text.toString())
    }

    @Test
    @Uat("TB-87")
    fun setOnTheSettingsPageTheButtonFollowsWithTheKeyboardUp() {
        on(InputMethodCatalog.ENGLISH)
        expand()
        assertEquals(s(R.string.word_hint_on), button()!!.contentDescription)
        // the settings page's switch writes the English page as this does
        h.service.postFcitxJob { setImOptions(InputMethodCatalog.ENGLISH, mapOf(EngineSettings.ENGLISH_SUGGEST to EngineOptions.FALSE)) }
        host.synced()
        host.until("the button off") { h.idle(); button()?.contentDescription == s(R.string.word_hint_off) }
        assertFalse(lit(button()!!))
    }

    @Test
    @Uat("TB-87")
    fun inThePanelItsStateIsItsPicture() {
        // ticked last on a phone's bar: no slot left, so first in ⋯'s panel
        on(InputMethodCatalog.ENGLISH, bar = "undo,redo,cursor_move,clipboard,quick_input,word_hint,|,emoji,handwriting,voice,hide")
        fun grid(): RecyclerView {
            expand()
            ToolbarSpacingUatTest.openMore(h)
            return KeyboardHarness.all(h.inputView).first { h.shown(it) && it is RecyclerView && it.layoutManager is GridLayoutManager } as RecyclerView
        }
        fun entry(grid: RecyclerView) = (grid.adapter as StatusAreaAdapter).entries.filterIsInstance<StatusAreaEntry.Bar>()
            .first { it.button == ToolbarButton.WordHint }
        assertEquals(null, button())
        var g = grid()
        entry(g).let {
            assertTrue(it.active)
            assertEquals(BarIcons.WORD_HINT, it.named)
        }
        val at = (g.adapter as StatusAreaAdapter).entries.indexOfFirst { it is StatusAreaEntry.Bar && it.button == ToolbarButton.WordHint }
        h.tap(g.findViewHolderForAdapterPosition(at)!!.itemView)
        host.synced()
        h.idle()
        assertEquals("False", stored())
        g = grid()
        entry(g).let {
            assertFalse(it.active)
            assertEquals(BarIcons.WORD_HINT_OFF, it.named)
        }
    }

    @Test
    @Uat("TB-88")
    fun midWordWhatIsTypedStaysAsTyped() {
        on(InputMethodCatalog.ENGLISH)
        typeLetters("hel")
        host.until("hel spelled") { composing() == "hel" }
        // candidates cover the toolbar while a word is spelled: pressed as the ⋯ panel's row would
        h.inputView.kawaiiBar.press(ToolbarButton.WordHint, h.bar)
        host.synced()
        h.idle()
        host.until("hel as typed") { h.field.text.toString() == "hel" && composing().isEmpty() }
        assertEquals("False", stored())
        typeLetters("lo")
        assertEquals("hello", h.field.text.toString())
        assertEquals("", composing())
    }

    @Test
    @Uat("TB-89")
    fun englishsAloneAndNotWhereItNeverSuggests() {
        on(InputMethodCatalog.PINYIN)
        expand()
        assertEquals(null, button())
        switchTo(InputMethodCatalog.ENGLISH)
        expand()
        assertTrue(button() != null)
        switchTo(InputMethodCatalog.PINYIN)
        assertEquals(null, button())
        host.down()
        for (field in listOf(InputType.TYPE_TEXT_VARIATION_PASSWORD, InputType.TYPE_TEXT_VARIATION_URI, InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS)) {
            on(InputMethodCatalog.ENGLISH, InputType.TYPE_CLASS_TEXT or field)
            expand()
            assertEquals("$field", null, button())
            host.down()
        }
    }

    @Test
    @Uat("TB-89")
    fun theToolbarButtonsPageSaysWhatItDoes() {
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "")
        SettingsHarness().use { st ->
            st.open(SettingsRoute.ToolbarButtons)
            val list = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<RecyclerView>().first()
            @Suppress("UNCHECKED_CAST")
            val adapter = list.adapter as DynamicListAdapter<ToolbarConfig.Item>
            val at = adapter.entries.indexOf(ToolbarConfig.Item.Button(ToolbarButton.WordHint, false))
            assertTrue(at in 0 until adapter.entries.indexOf(ToolbarConfig.Item.Divider))
            list.scrollToPosition(at)
            st.idle()
            val row = KeyboardHarness.all(list).filterIsInstance<TextView>().first { it.text.startsWith(st.s(R.string.im_word_hint)) }
            assertEquals("单词提示\n英文：切换单词提示和逐个字母上屏", row.text.toString())
        }
    }

    private companion object {
        const val DIR = "word-hint"
    }
}
