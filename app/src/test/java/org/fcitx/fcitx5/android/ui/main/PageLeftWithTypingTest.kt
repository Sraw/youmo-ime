/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.content.Intent
import android.net.Uri
import android.view.View
import android.widget.EditText
import android.widget.ImageButton
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import com.google.android.material.floatingactionbutton.FloatingActionButton
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.pinyin.CustomPhraseManager
import org.fcitx.fcitx5.android.data.pinyin.customphrase.PinyinCustomPhrase
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.learn.backup.BackupHead
import org.fcitx.fcitx5.android.engine.learn.backup.BackupInfo
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.data.pinyin.CommonWordsManager
import org.fcitx.fcitx5.android.data.voice.VoiceWritingManager
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.AddressSuffixesFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.behavior.BackupFragment
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.formatDateTime
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog

/** The keyboard's ⋯ opens another page while a dialog of the one shown holds what the user typed. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PageLeftWithTypingTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @After
    fun close() = st.close()

    private fun latest() = ShadowDialog.getLatestDialog() as AlertDialog

    private fun adding(typed: String): AlertDialog {
        st.open(SettingsRoute.AddressSuffixes(AddressSuffixesFragment.EMAIL))
        KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<FloatingActionButton>().single().performClick()
        st.idle()
        return latest().also { d -> KeyboardHarness.all(d.window!!.decorView).filterIsInstance<EditText>().single().setText(typed) }
    }

    private fun toKeys() = st.newIntent(Intent(Intent.ACTION_RUN).putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.Keys))

    private val on get() = st.page is AddressSuffixesFragment

    @Test
    @Uat("ST-653")
    fun whatIsTypedIsAskedAboutFirst() {
        val typing = adding("work.cn")
        toKeys()
        val asked = latest()
        assertTrue("asked", asked !== typing && asked.isShowing && typing.isShowing && on)
        asked.getButton(AlertDialog.BUTTON_NEGATIVE).performClick()
        st.idle()
        assertTrue("kept", on && typing.isShowing)
        toKeys()
        latest().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        st.idle()
        assertFalse("dropped", on)
        assertFalse("over the next page", typing.isShowing)
    }

    @Test
    fun withNothingTypedThePageOpensAtOnce() {
        val empty = adding("")
        toKeys()
        assertFalse(on)
        assertFalse(empty.isShowing)
    }

    // a dialog left over the next page crashed as it was answered
    @Test
    fun aPagesQuestionGoesWithIt() {
        prefs.set(AppPrefs.getInstance().internal.rememberedAddresses, "2\tzhang@qq.com")
        st.open(SettingsRoute.Addresses)
        st.pref(R.string.forget_all_addresses).performClick()
        st.idle()
        val asked = latest()
        assertTrue(asked.isShowing)
        toKeys()
        assertFalse(asked.isShowing)
    }

    private fun leftClosed(name: String, asked: AlertDialog) {
        assertTrue(name, asked.isShowing)
        toKeys()
        assertFalse("$name over the next page", asked.isShowing)
    }

    // answered over the next page, a restore's question closed the app and the keyboard
    @Test
    @Uat("ST-653")
    fun theQuestionsOfTheLearningBackupsGoWithTheirPages() {
        st.api.learned = { BackupResult(canRevert = true, backups = listOf(BackupInfo("a", BackupHead(1_765_000_000_000L, 1, 0, 0), own = true, size = 1))) }
        fun shown(route: SettingsRoute, title: () -> String): AlertDialog {
            st.open(route)
            until(route.toString(), step = st::idle) { title() in st.titles() }
            st.pref(title()).performClick()
            st.idle()
            return latest()
        }
        val kept = { formatDateTime(1_765_000_000_000L) }
        leftClosed("which act", shown(SettingsRoute.LearningBackups, kept))
        val acts = shown(SettingsRoute.LearningBackups, kept)
        acts.listView.performItemClick(null, 0, 0)
        st.idle()
        val restore = latest()
        assertTrue(restore !== acts)
        leftClosed("a restore", restore)
        leftClosed("a copy", shown(SettingsRoute.LearningBackups) { st.s(R.string.learning_save_copy) })
        leftClosed("the words' export", shown(SettingsRoute.UserWords) { st.s(R.string.export_words) })
    }

    @Test
    @Uat("ST-653")
    fun aBackupsQuestionGoesWithItsPage() {
        st.open(SettingsRoute.Backup())
        // 0.7.1's kind: asked about by its first entry alone
        val zip = ByteArrayOutputStream().also { out -> ZipOutputStream(out).use { it.putNextEntry(ZipEntry("metadata.json")) } }.toByteArray()
        val uri = Uri.parse("content://files/x.zip")
        shadowOf(st.activity.contentResolver).registerInputStreamSupplier(uri) { zip.inputStream() }
        (st.page as BackupFragment).picked(uri)
        until("asked", step = st::idle) { (ShadowDialog.getLatestDialog() as? AlertDialog)?.getButton(AlertDialog.BUTTON_NEGATIVE)?.isShown == true }
        leftClosed("a backup", latest())
    }

    private fun fields() = KeyboardHarness.all(latest().window!!.decorView).filterIsInstance<EditText>().toList()

    @Test
    @Uat("ST-653")
    fun whatIsTypedOutlivesThePageMadeAgain() {
        adding("work.cn")
        st.recreate()
        assertTrue(latest().isShowing)
        assertEquals("work.cn", fields().single().text.toString())
        toKeys()
        latest().getButton(AlertDialog.BUTTON_NEGATIVE).performClick()
        st.idle()
        assertTrue("typed still", on)
        ShadowDialog.getShownDialogs().last { it.isShowing }.dismiss()

        CustomPhraseManager.save(listOf(PinyinCustomPhrase("dz", 1, "北京市")))
        try {
            st.open(SettingsRoute.PinyinCustomPhrase)
            until("listed", step = st::idle) { st.texts().any { "北京市" in it } }
            val row = KeyboardHarness.all(st.activity.window.decorView).first { it.isShown && it is TextView && "北京市" in it.text }
            generateSequence(row as View) { it.parent as? View }.first { it.hasOnClickListeners() }.performClick()
            st.idle()
            fields().last().setText("北京市海淀区")
            st.recreate()
            until("asked again", step = st::idle) { latest().isShowing }
            assertEquals(listOf("dz", "1", "北京市海淀区"), fields().map { it.text.toString() })
            latest().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            st.idle()
            assertEquals("the one edited, not another", listOf("dz,1=北京市海淀区"), st.texts().filter { it.startsWith("dz") })
        } finally {
            toKeys()
            CustomPhraseManager.save(emptyList())
        }
    }

    private fun texts() = fields().map { it.text.toString() }

    private fun row(text: String) {
        fun row() = KeyboardHarness.all(st.activity.window.decorView).firstOrNull { it.isShown && it is TextView && text in it.text }
        until(text, step = st::idle) { row() != null }
        generateSequence(row()) { it.parent as? View }.first { it.hasOnClickListeners() }.performClick()
        st.idle()
    }

    // [typed] into the dialog's last field: the page is not left unasked, and made again asks the same
    private fun typingIsKept(name: String, route: SettingsRoute, typed: String, open: () -> Unit) {
        st.open(route)
        open()
        val was = texts()
        fields().last().setText(typed)
        val page = st.page.javaClass
        toKeys()
        latest().getButton(AlertDialog.BUTTON_NEGATIVE).performClick()
        st.idle()
        assertEquals("$name: asked first", page, st.page.javaClass)
        st.recreate()
        until("$name: asked again", step = st::idle) { latest().isShowing && fields().size == was.size }
        assertEquals(name, was.dropLast(1) + typed, texts())
        val again = latest()
        toKeys()
        latest().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        st.idle()
        assertFalse("$name: left with its page", again.isShowing)
    }

    @Test
    @Uat("ST-653")
    fun whatIsTypedInTheWordPagesIsKeptAndAskedAbout() {
        st.api.userWords += UserWord("公园", "gong'yuan", UserWord.Kind.ADDED)
        CommonWordsManager.write(CommonWords.of(listOf(CommonWords.Word("你好", checkNotNull(CommonWords.syllables("你好", "ni hao")), listOf("您好")))))
        VoiceWritingManager.write(listOf(VoiceWriting.Rule("微信", "WeChat")))
        fun add() {
            val fab = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<FloatingActionButton>().single()
            until("the add button", step = st::idle) { fab.isShown && fab.hasOnClickListeners() }
            fab.performClick()
            st.idle()
        }
        val words = SettingsRoute.UserWordList(UserWord.Kind.ADDED.name)
        try {
            typingIsKept("a word edited", words, "gong yuan r") {
                row("公园")
                latest().listView.performItemClick(null, 0, 0)
                st.idle()
            }
            typingIsKept("a word added", words, "bei jing", ::add)
            typingIsKept("an English word", SettingsRoute.UserWordList("", english = true), "youmo", ::add)
            typingIsKept("a common word", SettingsRoute.CommonWords, "您好\n你们好") { row("你好") }
            typingIsKept("how voice writes a word", SettingsRoute.VoiceWriting, "Weixin") {
                fun pen() = KeyboardHarness.all(st.activity.window.decorView).firstOrNull { it.isShown && it is ImageButton && "微信" in "${it.contentDescription}" }
                until("微信", step = st::idle) { pen() != null }
                pen()!!.performClick()
                st.idle()
            }
            typingIsKept("a nine key's letters", SettingsRoute.T9Letters, "abcd") {
                st.idle()
                KeyboardHarness.all(st.activity.window.decorView).first { it.isShown && it.hasOnClickListeners() && "abc" in "${it.contentDescription}".lowercase() }.performClick()
                st.idle()
            }
        } finally {
            CommonWordsManager.write(CommonWords.EMPTY)
            VoiceWritingManager.write(emptyList())
        }
    }

    // turned with a word looked for, the list was whole again under a box still holding the word, or the search empty
    @Test
    fun aSearchOutlivesThePageMadeAgain() {
        fun box() = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<EditText>().single()
        st.api.userWords += listOf(UserWord("公园", "gong'yuan", UserWord.Kind.ADDED), UserWord("北京", "bei'jing", UserWord.Kind.ADDED))
        for ((route, looked, other) in listOf(
            Triple(SettingsRoute.UserWordList(UserWord.Kind.ADDED.name), "公园", "北京"),
            Triple(SettingsRoute.Search, st.s(R.string.key_drawing), null),
        )) {
            st.open(route)
            box().setText(looked)
            fun found() = KeyboardHarness.all(st.activity.window.decorView).any { it.isShown && it is TextView && it !is EditText && looked in it.text }
            until("$route found", step = st::idle) { found() && st.texts().none { it == other } }
            st.recreate()
            assertEquals("$route", looked, box().text.toString())
            until("$route found again", step = st::idle) { found() && st.texts().none { it == other } }
        }
    }
}
