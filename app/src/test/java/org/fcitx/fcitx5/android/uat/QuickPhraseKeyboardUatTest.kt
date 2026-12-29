/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.os.PersistableBundle
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.quickphrase.QuickPhraseManager
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.menuTitles
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.utils.parcelable
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowToast
import java.io.File

/** Quick input on the keyboard: the zhuyin keyboards lending their place to the full one, a candidate's card. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class QuickPhraseKeyboardUatTest {

    private var h = KeyboardHarness()

    private val addr = QuickPhraseEntry("addr", "北京市海淀区\n3 号楼")

    @Before
    fun phone() {
        phoneStorage()
        File(HostConfigDir.inUse(ConfigHome.DATA).dir, QuickPhraseBook.DIR).deleteRecursively()
    }

    @After
    fun close() = h.close()

    private fun s(id: Int, vararg args: Any) = h.service.getString(id, *args)

    private fun quickInput(on: Boolean) {
        val aux = if (on) FormattedText(arrayOf("快速输入: "), intArrayOf(0), -1) else FormattedText.Empty
        h.emit(HostEvent.InputPanel(FormattedText.Empty, aux, FormattedText.Empty, quickPhrase = on))
    }

    private fun lettersShown() = "q" in h.texts() && "p" in h.texts()

    // the zhuyin keyboards send no letters: they give way to the full keyboard, and an input method chosen meanwhile
    // keeps its own letters
    @Test
    @Uat("QU-12")
    fun theZhuyinKeyboardsLendTheirPlaceToTheFullKeyboard() {
        val told = AppPrefs.getInstance().internal.zhuyinTraditionalTold
        val wasTold = told.getValue()
        told.setValue(true)
        try {
            for (keyboard in listOf(ImKeyboard.ZHUYIN_FULL, ImKeyboard.ZHUYIN_NINE)) {
                h.close()
                h = KeyboardHarness(keyboards = ImKeyboards.Chosen(pinyin = keyboard)).apply {
                    api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH)
                    api.enabledIme = api.availableIme
                }
                h.start()
                assertTrue("$keyboard: ${h.texts()}", zhuyinShown() && !lettersShown())
                quickInput(true)
                assertTrue("$keyboard: ${h.texts()}", lettersShown() && !zhuyinShown())
                quickInput(false)
                assertTrue("$keyboard: ${h.texts()}", zhuyinShown())
                quickInput(true)
                h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
                quickInput(false)
                assertTrue("$keyboard: ${h.texts()}", lettersShown() && !zhuyinShown())
                h.emit(HostEvent.InputMethodChanged(KeyboardHarness.PINYIN))
                assertTrue("$keyboard: ${h.texts()}", zhuyinShown())
            }
        } finally {
            told.setValue(wasTold)
        }
    }

    private fun zhuyinShown() = h.texts().any { it.contains('ㄅ') }

    private fun numbersShown() = "=" in h.texts() && "%" in h.texts()

    private fun nineShown() = "GHI" in h.texts()

    // its keywords are letters: from the number keyboard it shows the input method's letters (九键's, a zhuyin keyboard's
    // stand-in) and they stay once it ends, as from the letters; 123 within it is the number keyboard again
    @Test
    @Uat("QU-33")
    fun fromTheNumberKeyboardQuickInputShowsTheLetters() {
        val told = AppPrefs.getInstance().internal.zhuyinTraditionalTold
        val wasTold = told.getValue()
        told.setValue(true)
        try {
            val shown = mapOf<ImKeyboard, () -> Boolean>(
                ImKeyboard.FULL to ::lettersShown,
                ImKeyboard.NINE_KEYS to ::nineShown,
                ImKeyboard.ZHUYIN_NINE to ::zhuyinShown,
            )
            for ((keyboard, letters) in shown) {
                h.close()
                h = KeyboardHarness(keyboards = ImKeyboards.Chosen(pinyin = keyboard))
                h.start()
                h.tap(h.key("123"))
                assertTrue("$keyboard: ${h.texts()}", numbersShown())
                quickInput(true)
                val typed = if (keyboard == ImKeyboard.ZHUYIN_NINE) ::lettersShown else letters
                assertTrue("$keyboard: ${h.texts()}", typed() && !numbersShown())
                h.tap(h.key("123"))
                quickInput(true)
                assertTrue("$keyboard, 123 within it: ${h.texts()}", numbersShown())
                quickInput(false)
                assertTrue("$keyboard, after it: ${h.texts()}", numbersShown())
                h.tap(h.key(s(R.string.picker_back)))
                quickInput(true)
                quickInput(false)
                assertTrue("$keyboard, ended: ${h.texts()}", letters() && !numbersShown())
            }
        } finally {
            told.setValue(wasTold)
        }
    }

    // from the symbols or the emoji panel too: the panel gives way to the letters, which stay once it ends
    @Test
    @Uat("QU-33")
    fun fromAPanelQuickInputShowsTheLetters() {
        val panels = mapOf<String, () -> Unit>(
            "symbols" to { h.tap(h.key("符")) },
            "emoji" to { h.tap(h.described(s(R.string.a11y_key_emoji))) },
        )
        for ((panel, open) in panels) {
            h.close()
            h = KeyboardHarness()
            h.start()
            open()
            assertFalse("$panel: ${h.texts()}", lettersShown())
            quickInput(true)
            assertTrue("$panel: ${h.texts()}", lettersShown())
            quickInput(false)
            assertTrue("$panel, ended: ${h.texts()}", lettersShown())
        }
    }

    // shown as a list, its ← goes back to the letters, not the number keyboard it was opened over
    @Test
    @Uat("QU-33")
    fun fromTheNumberKeyboardTheListGoesBackToTheLetters() {
        val list = AppPrefs.getInstance().internal.quickPhraseList
        list.setValue(true)
        try {
            h.start()
            h.tap(h.key("123"))
            h.api.candidates = arrayOf(CandidateWord("", "👻", "ghost"))
            quickInput(true)
            h.emit(HostEvent.Candidates(1, h.api.candidates.toList()))
            h.waitFor("the list") { shownText("ghost") != null }
            h.tap(h.described(s(R.string.back_to_keyboard)))
            h.waitFor("the keys") { lettersShown() }
            assertFalse(h.texts().toString(), numbersShown())
        } finally {
            list.setValue(false)
        }
    }

    private fun candidates(vararg words: String) {
        h.api.candidates = Array(words.size) { CandidateWord(if (it == 0) "addr" else "", words[it], "") }
        h.emit(HostEvent.Candidates(words.size, h.api.candidates.toList()))
    }

    private fun lines(): List<String> {
        val m = h.inputView.candidateActionMenu ?: error("no menu")
        return (0 until m.listView!!.adapter.count).map { m.listView!!.adapter.getItem(it).toString() }
    }

    private fun longPress(word: String) {
        val text = KeyboardHarness.all(h.inputView).filterIsInstance<TextView>().first { h.shown(it) && it.text.toString() == word }
        generateSequence(text as View) { it.parent as? View }.first { it.isLongClickable }.performLongClick()
        h.idle()
    }

    private fun pick(label: String) {
        val at = lines().indexOf(label)
        check(at > 0) { "no $label in ${lines()}" }
        h.inputView.candidateActionMenu!!.performItemClick(at)
        h.idle()
    }

    @Test
    @Uat("QU-17")
    fun aCandidatesCardCommitsCopiesEditsDeletesAndUndoes() {
        QuickPhraseManager.put(null, addr, now = 1)
        h.start()
        h.api.quickPhrases[0] = QuickPhraseBook.Found(addr.key, addr.content, true)
        h.api.quickPhrases[1] = QuickPhraseBook.Found("ghost", "👻", false)
        candidates("北京市海淀区⏎", "👻")
        longPress("👻")
        assertEquals(listOf(s(R.string.quick_phrase_commit), s(R.string.quick_phrase_copy)), lines().drop(1))
        pick(s(R.string.quick_phrase_copy))
        assertEquals("👻", h.service.getSystemService(ClipboardManager::class.java).primaryClip!!.getItemAt(0).text.toString())
        // the user's own: its whole text copied, not the bar's excerpt
        longPress("北京市海淀区⏎")
        assertEquals(listOf(s(R.string.quick_phrase_commit), s(R.string.quick_phrase_copy), s(R.string.edit), s(R.string.delete)), lines().drop(1))
        pick(s(R.string.quick_phrase_copy))
        assertEquals(addr.content, h.service.getSystemService(ClipboardManager::class.java).primaryClip!!.getItemAt(0).text.toString())
        longPress("北京市海淀区⏎")
        h.api.calls.clear()
        pick(s(R.string.quick_phrase_commit))
        h.waitFor("selected") { h.api.calls.any { it == "select(0, 北京市海淀区⏎)" } }
        longPress("北京市海淀区⏎")
        pick(s(R.string.edit))
        val opened = shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity
        assertEquals(MainActivity::class.java.name, opened.component?.className)
        assertEquals(
            SettingsRoute.QuickPhrase(edit = true, key = addr.key, content = addr.content, existing = true),
            opened.parcelable<SettingsRoute>(MainActivity.EXTRA_SETTINGS_ROUTE),
        )
        longPress("北京市海淀区⏎")
        h.api.calls.clear()
        pick(s(R.string.delete))
        h.waitFor("deleted") { QuickPhraseManager.load().isEmpty() && "reloadConfig()" in h.api.calls }
        assertEquals(listOf(s(R.string.quick_phrase_deleted), s(R.string.undo)), lines().drop(1))
        h.api.calls.clear()
        pick(s(R.string.undo))
        h.waitFor("back") { QuickPhraseManager.load() == listOf(addr) && "reloadConfig()" in h.api.calls }
    }

    private fun shownText(starts: String) =
        KeyboardHarness.all(h.inputView).filterIsInstance<TextView>().firstOrNull { h.shown(it) && it.text.toString().startsWith(starts) }

    @Test
    @Uat("QU-31")
    fun shownAsAListThePhrasesAreRowsInPlaceOfTheKeysATapCommits() {
        val list = AppPrefs.getInstance().internal.quickPhraseList
        list.setValue(true)
        try {
            h.start()
            h.api.candidates = arrayOf(CandidateWord("", "北京市海淀区\n3 号楼", "家"), CandidateWord("", "👻", "ghost"))
            quickInput(true)
            h.emit(HostEvent.Candidates(2, h.api.candidates.toList()))
            h.waitFor("the list") { shownText("家") != null }
            assertFalse("the keys gave way", lettersShown())
            assertNull("no folders, no tabs", shownText(s(R.string.quick_phrase_all)))
            // the note a line above the phrase, the whole of a phrase of two lines
            assertEquals("家\n北京市海淀区\n3 号楼", shownText("家")!!.text.toString())
            h.after(500)
            h.capture("QuickPhraseKeyboardUatTest/list")
            h.api.calls.clear()
            h.tap(generateSequence(shownText("ghost") as View) { it.parent as? View }.first { it.isClickable })
            h.waitFor("selected") { "select(1, 👻)" in h.api.calls }
            quickInput(false)
            h.waitFor("the keys back") { lettersShown() }
            // back to the keys for a keyword: the list stays away till 快速输入 is entered again
            quickInput(true)
            h.waitFor("the list again") { shownText("家") != null }
            h.tap(h.described(s(R.string.back_to_keyboard)))
            h.waitFor("the keys") { lettersShown() }
            quickInput(true)
            assertTrue("not opened again in the same 快速输入", lettersShown())
            quickInput(false)
            list.setValue(false)
            quickInput(true)
            assertTrue("as the bar shows it: the keys stay", lettersShown())
        } finally {
            list.setValue(false)
        }
    }

    @Test
    @Uat("QU-34")
    fun aListOfEntriesInFoldersShowsOneFolderAtATime() {
        val list = AppPrefs.getInstance().internal.quickPhraseList
        list.setValue(true)
        try {
            h.start()
            h.api.candidates = arrayOf(CandidateWord("", "北京市海淀区", "家"), CandidateWord("", "下午三点开会", "会议"), CandidateWord("", "＋添加", ""))
            h.api.quickFolders[""] = listOf(0, 2)
            h.api.quickFolders["工作"] = listOf(1, 2)
            quickInput(true)
            h.emit(HostEvent.Candidates(3, h.api.candidates.toList()))
            h.waitFor("the tabs") { shownText(s(R.string.quick_phrase_unfiled)) != null && shownText("家") != null }
            assertNotNull("全部 first, all of them", shownText(s(R.string.quick_phrase_all)))
            assertNotNull(shownText("会议"))
            h.tap(shownText("工作")!!)
            h.waitFor("the folder's alone") { shownText("家") == null && shownText("会议") != null }
            assertNotNull("＋添加 in every folder", shownText("＋添加"))
            // its ＋添加 adds there
            h.waitFor("the host told") { "quickListShown(工作)" in h.api.calls }
            h.after(500)
            h.capture("QuickPhraseKeyboardUatTest/folders")
            h.api.calls.clear()
            h.tap(generateSequence(shownText("会议") as View) { it.parent as? View }.first { it.isClickable })
            h.waitFor("its place in the whole list") { "select(1, 下午三点开会)" in h.api.calls }
            quickInput(false)
            h.waitFor("the keys back") { lettersShown() }
            quickInput(true)
            h.emit(HostEvent.Candidates(3, h.api.candidates.toList()))
            h.waitFor("on 全部 again") { shownText("家") != null && shownText("会议") != null }
        } finally {
            list.setValue(false)
            h.api.quickFolders.clear()
        }
    }

    private fun held(text: String) {
        val v = KeyboardHarness.all(h.inputView).first { h.shown(it) && it is TextView && it.text.toString().startsWith(text) }
        generateSequence(v) { it.parent as? View }.first { it.isLongClickable }.performLongClick()
        h.idle()
    }

    private fun menuTitles(): List<String> = h.menuTitles()

    @Test
    @Uat("QU-18")
    fun theClipboardSavesAnEntryAsQuickInputButNotAPasswordNorOneTooLong() {
        h.start()
        h.copied("北京市海淀区 3 号楼")
        h.clipboard("北京市海淀区 3 号楼")
        held("北京市海淀区 3 号楼")
        h.menuPick(s(R.string.clipboard_save_quick_phrase))
        val opened = shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity
        assertEquals(
            SettingsRoute.QuickPhrase(edit = true, content = "北京市海淀区 3 号楼"),
            opened.parcelable<SettingsRoute>(MainActivity.EXTRA_SETTINGS_ROUTE),
        )
        // past the page's limit, told and not opened (its text would not fit the Intent)
        val long = "长".repeat(QuickPhraseBook.MAX_CONTENT + 1)
        h.copied(long)
        h.waitFor("the long one listed") { KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && it.text.startsWith("长长长") } }
        held("长长长")
        h.menuPick(s(R.string.clipboard_save_quick_phrase))
        assertNull(shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity)
        assertEquals(s(R.string.quick_phrase_too_long_to_save, QuickPhraseBook.MAX_CONTENT), ShadowToast.getTextOfLatestToast())
        // a password (shown as dots): not offered. The clipboard's object outlives the test: its last stored put back after
        val cm = org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
        val stampWas = cm.lastClipTimestamp
        val entryWas = cm.lastEntry
        try {
            cm.lastClipTimestamp = -1L
            cm.lastEntry = null
            val clip = ClipData.newPlainText("", "mima1234").apply {
                description.extras = PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }
            }
            h.service.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
            h.waitFor("stored") { org.fcitx.fcitx5.android.data.clipboard.ClipboardManager.lastEntry?.text == "mima1234" }
            h.waitFor("dots listed") { KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && it.text.startsWith("•") } }
            held("•")
            assertTrue(menuTitles().toString(), s(R.string.delete) in menuTitles())
            assertFalse(menuTitles().toString(), s(R.string.clipboard_save_quick_phrase) in menuTitles())
        } finally {
            cm.lastClipTimestamp = stampWas
            cm.lastEntry = entryWas
        }
    }

    @Test
    @Uat("QU-340")
    fun aPhraseOfVariablesIsCopiedAsItIsNow() {
        h.start()
        val clipboard = h.service.getSystemService(ClipboardManager::class.java)
        for ((now, copied) in listOf("12:30:07" to "12:30:07", null to "\$hour:\$minute:\$second")) {
            h.api.candidateSays = { now }
            h.api.quickPhrases[0] = QuickPhraseBook.Found("sj", "\$hour:\$minute:\$second", mine = true)
            candidates("12:30:05")
            longPress("12:30:05")
            pick(s(R.string.quick_phrase_copy))
            h.idle()
            assertEquals(copied, clipboard.primaryClip!!.getItemAt(0).text.toString())
        }
    }
}
