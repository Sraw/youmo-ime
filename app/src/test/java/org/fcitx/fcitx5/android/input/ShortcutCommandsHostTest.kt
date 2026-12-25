/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.text.InputType
import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.data.InputFeedbacks.InputFeedbackMode
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPage
import org.fcitx.fcitx5.android.input.clipboard.ClipboardWindow
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** The commands of 0.8.1 that pick, switch, break a line, delete a word or press the bar's buttons, on a key's swipe through a real host. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class ShortcutCommandsHostTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule(order = 1)
    val host = HostKeyboardRule("shortcut-commands")

    private val h get() = host.h
    private val text get() = h.field.text.toString()
    private val im get() = host.fcitx.inputMethodEntryCached.uniqueName
    private val keyboard get() = AppPrefs.getInstance().keyboard

    /** Q's, W's and E's down swipes, the typing guard off. */
    private fun set(vararg commands: KeyCommand) {
        val all = commands.zip("qwe".toList()).fold(SwipeSlots.Default) { s, (c, key) -> s.with("full/$key", up = false, SwipeSlot.Command(c)) }
        prefs.set(AppPrefs.getInstance().internal.keySwipes, all.serialize())
        prefs.set(keyboard.swipeGuardTyping, false)
    }

    private fun down(key: String) {
        val k = h.key(key)
        h.swipe(k, 0f, k.height * 1.3f)
        host.synced()
        h.idle()
    }

    private fun type(keys: String) {
        keys.forEach { h.tap(h.key(it.toString())) }
        host.synced()
    }

    private fun enable(vararg ims: String) {
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(*ims))
            activateIme(ims.first())
        }
        host.until("on ${ims.first()}") { im == ims.first() }
    }

    private fun write(before: String) {
        h.field.setText(before)
        h.field.setSelection(before.length)
        h.idle()
        host.synced()
    }

    private fun string(id: Int, vararg args: Any) = h.service.getString(id, *args)

    @Test
    @Uat("KB-508")
    fun theSecondAndThirdOfWhatIsTypedAlone() {
        set(KeyCommand.Candidate2, KeyCommand.Candidate3)
        host.up()
        h.start()
        down("q")
        assertEquals("nothing typed", "", text)
        fun shown() = host.fcitx.candidatesCached.candidates.map { it.text }
        type("ni")
        val two = shown()
        assertEquals("the test's words", 2, two.size)
        down("w")
        assertEquals("no third", "" to "ni", text to host.preedit)
        down("q")
        host.until("the second") { text == two[1] }
        write("")
        enable(InputMethodCatalog.ENGLISH)
        type("hel")
        val typed = text to host.preedit
        down("q")
        assertEquals("English's words are left", typed, text to host.preedit)
    }

    @Test
    @Uat("KB-508")
    fun theSecondOfQuickInputInEnglishToo() {
        set(KeyCommand.Candidate2)
        host.up(side = { home -> TinyEngine(home).also { File(home, "data/${QuickPhraseBook.DIR}/${QuickPhraseBook.MINE}").apply { parentFile!!.mkdirs() }.writeText("yx 甲\nyx 乙\n") } })
        h.start()
        enable(InputMethodCatalog.ENGLISH)
        h.service.postFcitxJob { triggerQuickPhrase() }
        host.synced()
        type("yx")
        host.until("both", state = { "${host.fcitx.candidatesCached} ${host.fcitx.inputPanelCached}" }) { host.fcitx.candidatesCached.candidates.size > 1 }
        val second = host.fcitx.candidatesCached.candidates[1].text
        down("q")
        assertEquals(second, text)
    }

    @Test
    @Uat("KB-509")
    fun englishAndBackToTheChineseOneLeft() {
        set(KeyCommand.SwitchLanguage)
        host.up()
        h.start()
        enable(InputMethodCatalog.WUBI, InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH)
        down("q")
        host.until("English") { im == InputMethodCatalog.ENGLISH }
        down("q")
        host.until("the one left, not the first") { im == InputMethodCatalog.WUBI }
        enable(InputMethodCatalog.PINYIN)
        down("q")
        assertEquals(InputMethodCatalog.PINYIN, im)
        assertEquals(listOf(string(R.string.no_english_added)), h.noticeTexts())
    }

    @Test
    @Uat("KB-509")
    fun openedAgainInEnglishTheOneLastUsed() {
        set(KeyCommand.SwitchLanguage)
        host.up()
        h.start()
        enable(InputMethodCatalog.ENGLISH, InputMethodCatalog.PINYIN, InputMethodCatalog.WUBI)
        for (next in listOf(InputMethodCatalog.WUBI, InputMethodCatalog.ENGLISH)) {
            h.service.postFcitxJob { activateIme(next) }
            host.until("on $next") { im == next }
        }
        host.reopened().start()
        host.until("in English", state = { im }) { im == InputMethodCatalog.ENGLISH }
        down("q")
        host.until("the one last used, not the first") { im == InputMethodCatalog.WUBI }
    }

    @Test
    @Uat("KB-510")
    fun aNamedInputMethodAndOneNotAdded() {
        set(KeyCommand.ImWubi, KeyCommand.ImEnglish)
        host.up()
        h.start()
        enable(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH)
        down("q")
        assertEquals(InputMethodCatalog.PINYIN, im)
        assertEquals(listOf(string(R.string.input_method_not_added, "五笔")), h.noticeTexts())
        enable(InputMethodCatalog.PINYIN, InputMethodCatalog.WUBI, InputMethodCatalog.ENGLISH)
        repeat(2) {
            down("q")
            host.until("wubi, and still there") { im == InputMethodCatalog.WUBI }
        }
        down("w")
        host.until("English") { im == InputMethodCatalog.ENGLISH }
    }

    @Test
    @Uat("KB-511")
    fun theWordBeforeGoesAndComesBack() {
        set(KeyCommand.DeleteWord, KeyCommand.Restore)
        host.up()
        h.start()
        for ((before, after) in listOf(
            "hello world " to "hello ", "你好，" to "你好", "好😀" to "好", "用iPhone" to "用", "一\n" to "一", "" to "",
        )) {
            write(before)
            down("q")
            assertEquals("before [$before]", after, text)
        }
        write("say hello")
        down("q")
        down("w")
        assertEquals("恢复 puts it back", "say hello", text)
        h.field.setSelection(0, 2)
        h.idle()
        down("q")
        assertEquals("the selection alone", "y hello", text)
        write("好")
        type("ni")
        down("q")
        assertEquals("what is typed alone", "好" to "", text to host.preedit)
        h.start(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD, fieldId = 7, prefill = { it.setText("two words") })
        host.synced()
        down("q")
        assertEquals("one character of a password", "two word", text)
    }

    @Test
    @Uat("KB-511")
    fun anEnglishWordBeingTypedComesBack() {
        set(KeyCommand.DeleteWord, KeyCommand.Restore)
        host.up()
        h.start()
        enable(InputMethodCatalog.ENGLISH)
        write("say ")
        type("hel")
        down("q")
        assertEquals("say " to "", text to host.preedit)
        down("w")
        assertEquals("say hel", text)
    }

    @Test
    @Uat("KB-511")
    fun aFieldThatTellsNoTextHasOneCharacterDeleted() {
        set(KeyCommand.DeleteWord)
        host.up()
        h.start(prefill = { it.setText("two words") })
        h.textNeverTold = true
        h.field.setSelection(9)
        h.idle()
        host.synced()
        down("q")
        assertEquals("two word", text)
        h.field.setSelection(0)
        h.idle()
        down("q")
        assertEquals("nothing before the cursor", "two word", text)
    }

    @Test
    @Uat("KB-512")
    fun aNewLineIsNeverTheFieldsReturn() {
        set(KeyCommand.NewLine)
        host.up()
        h.start(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE)
        type("ni")
        down("q")
        host.until("the first candidate, then a line") { text.length == 2 && text.endsWith("\n") }
        h.start(imeOptions = EditorInfo.IME_ACTION_SEARCH, fieldId = 7, prefill = { it.setText("a") })
        host.synced()
        down("q")
        assertEquals("a", text)
        assertEquals(listOf(string(R.string.new_line_not_here)), h.noticeTexts())
    }

    @Test
    @Uat("KB-513")
    fun kaomojiOpens() {
        set(KeyCommand.Kaomoji)
        host.up()
        h.start()
        down("q")
        val windows = h.inputView.windowManager
        assertEquals(PickerWindow.Key.Emoticon, (windows.currentWindow as PickerWindow).key)
    }

    @Test
    @Uat("KB-513")
    fun theFavoritesOpenWithAFreshCopyToo() {
        set(KeyCommand.ClipboardFavorites)
        host.up()
        h.start()
        h.copied("刚复制的")
        down("q")
        assertEquals(ClipboardWindow::class.java, h.inputView.windowManager.currentWindow?.javaClass)
        assertEquals(ClipboardPage.Favorites.name, AppPrefs.getInstance().internal.clipboardPage.getValue())
    }

    @Test
    @Uat("KB-514")
    fun oneHandedAndTheFeedbacksAreTheBarsButtons() {
        set(KeyCommand.OneHanded, KeyCommand.KeySound, KeyCommand.KeyVibration)
        host.up()
        h.start()
        fun style() = KeyboardStyles.shown(h.service, landscape = false)
        fun was(mode: InputFeedbackMode) = if (mode == InputFeedbackMode.Enabled) InputFeedbackMode.Disabled else InputFeedbackMode.Enabled
        for ((key, pref) in listOf("w" to keyboard.soundOnKeyPress, "e" to keyboard.hapticOnKeyPress)) {
            assertEquals(InputFeedbackMode.FollowingSystem, pref.getValue())
            down(key)
            val first = pref.getValue()
            down(key)
            assertEquals("fixed, and the other way", was(first), pref.getValue())
        }
        down("q")
        assertEquals(KeyboardStyle.ONE_HANDED, style())
        down("q")
        assertEquals(KeyboardStyle.NORMAL, style())
        KeyboardStyles.set(h.service, landscape = false, KeyboardStyle.FLOATING)
        h.relayout()
        down("q")
        assertEquals(KeyboardStyle.FLOATING, style())
        assertEquals(true, string(R.string.one_handed_not_floating) in h.noticeTexts())
        KeyboardStyles.set(h.service, landscape = false, KeyboardStyle.NORMAL)
    }
}
