/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.net.Uri
import android.os.Looper
import android.widget.CheckBox
import android.widget.EditText
import android.widget.ImageButton
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.floatingactionbutton.FloatingActionButton
import com.google.android.material.materialswitch.MaterialSwitch
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.voice.VoiceWritingManager
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import org.fcitx.fcitx5.android.input.voice.VoiceWriting.Rule
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.VoiceWritingFragment
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.time.Duration
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import org.fcitx.fcitx5.android.until as waitUntil

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceWritingPageUatTest {

    @Before
    fun phone() = phoneStorage()

    private val api = FakeHostApi()
    private val st = SettingsHarness(api)
    private val activity get() = st.activity

    @After
    fun close() = st.close()

    private fun idle() = st.idle()

    private fun until(what: String, test: () -> Boolean) =
        waitUntil(what, { "; shown ${shown()}" }, step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }, done = test)

    private fun s(id: Int, vararg args: Any) = st.s(id, *args)

    private fun views() = KeyboardHarness.all(activity.window.decorView)

    private fun shown(): List<String> = views().filter { it.isShown && it is TextView }.map { (it as TextView).text.toString() }.toList()

    // the list's, not the page's examples above it
    private fun rows() = views().filterIsInstance<RecyclerView>().flatMap { KeyboardHarness.all(it) }
        .filter { it.isShown && it is TextView }.map { (it as TextView).text.toString() }.filter { " → " in it }.toList()

    private fun dialog(): AlertDialog {
        until("a dialog showing") { ShadowDialog.getLatestDialog()?.isShowing == true }
        return ShadowDialog.getLatestDialog() as AlertDialog
    }

    private fun said(d: AlertDialog) = KeyboardHarness.all(d.window!!.decorView).filterIsInstance<TextView>().joinToString("\n") { it.text }

    private val page get() = st.page as VoiceWritingFragment

    // the row's edit button, as a tap on it
    private fun editRow(text: String) {
        val row = views().filterIsInstance<RecyclerView>().single().let { list -> (0 until list.childCount).map(list::getChildAt) }
            .single { r -> KeyboardHarness.all(r).any { it is TextView && it.text.toString() == text } }
        KeyboardHarness.all(row).filterIsInstance<ImageButton>().single { it.isShown }.performClick()
        idle()
    }

    private fun sayer(): MutableList<String> {
        EngineNotices.forgetToldOnce()
        val said = ArrayList<String>()
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
        return said
    }

    private fun file() = File(HostConfigDir.inUse(ConfigHome.DATA).dir, VoiceWritingManager.FILE)

    // leaving saves it, off the main thread
    private fun savedAs(text: String) {
        st.open(SettingsRoute.About)
        until("saved") { file().isFile && file().readText() == text }
    }

    @Test
    @Uat("VO-72")
    fun aRuleAddedImportedExportedSavedAndAllDeleted() {
        VoiceWritingManager.write(listOf(Rule("微信", "WeChat")), listOf("微 信\tx"))
        try {
            st.open(SettingsRoute.VoiceWriting)
            until("read") { rows() == listOf("微信 → WeChat") }
            assertTrue(shown().toString(), s(R.string.voice_writing_page_unread, 1) in shown())
            views().filterIsInstance<FloatingActionButton>().single().performClick()
            idle()
            val d = dialog()
            val (saidField, writtenField) = KeyboardHarness.all(d.window!!.decorView).filterIsInstance<EditText>().toList()
            saidField.setText("微 信")
            writtenField.setText("x")
            d.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            idle()
            assertEquals(s(R.string.voice_writing_mark_in_said), saidField.error?.toString())
            saidField.setText("微信")
            d.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            idle()
            assertEquals(s(R.string.voice_writing_listed), saidField.error?.toString())
            saidField.setText("公斤")
            writtenField.setText(" kg ")
            KeyboardHarness.all(d.window!!.decorView).filterIsInstance<CheckBox>().single().isChecked = true
            d.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            idle()
            until("added") { rows() == listOf("微信 → WeChat", "公斤 → kg\n${s(R.string.voice_writing_after_number_shown)}") }

            val from = Uri.parse("content://writing.test/import.txt")
            shadowOf(activity.contentResolver).registerInputStream(from, ByteArrayInputStream("微信\tWeixin\n克\tg\t数字后\n坏\n".toByteArray()))
            page.importRules(from)
            val asked = dialog()
            assertTrue(said(asked), s(R.string.voice_writing_import_counts, 1, 1, 1) in said(asked))
            assertTrue(said(asked), s(R.string.common_words_import_line, 3, "坏", s(R.string.voice_writing_no_written)) in said(asked))
            asked.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            idle()
            until("imported") { rows().size == 3 && rows()[0] == "微信 → Weixin" }

            assertTrue(shown().toString(), s(R.string.voice_writing_import_done, 1, 1) in shown())
            views().first { it.isShown && it is TextView && it.text.toString() == s(R.string.undo) }.performClick()
            until("undone") { rows() == listOf("微信 → WeChat", "公斤 → kg\n${s(R.string.voice_writing_after_number_shown)}") }
            shadowOf(activity.contentResolver).registerInputStream(from, ByteArrayInputStream("微信\tWeixin\n克\tg\t数字后\n坏\n".toByteArray()))
            page.importRules(from)
            dialog().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            until("imported again") { rows().size == 3 }

            val whole = "# youmo-voice-writing 1\n微信\tWeixin\n公斤\tkg\t数字后\n克\tg\t数字后\n微 信\tx\n"
            val to = Uri.parse("content://writing.test/export.txt")
            val exported = ByteArrayOutputStream()
            shadowOf(activity.contentResolver).registerOutputStream(to, exported)
            page.exportRules(to)
            until("exported") { exported.size() > 0 }
            assertEquals(whole, exported.toString(Charsets.UTF_8))
            savedAs(whole)

            st.open(SettingsRoute.VoiceWriting)
            until("read again") { rows().size == 3 }
            page.deleteAll()
            val sure = dialog()
            assertTrue(said(sure), s(R.string.voice_writing_delete_all_unread, 3, 1) in said(sure))
            sure.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            idle()
            until("none") { rows().isEmpty() }
            // the lines that did not read go with them
            assertFalse(shown().toString(), s(R.string.voice_writing_page_unread, 1) in shown())
            assertTrue(shown().toString(), s(R.string.removed_n_items, 4) in shown())
            views().first { it.isShown && it is TextView && it.text.toString() == s(R.string.undo) }.performClick()
            until("back, and what did not read") { rows().size == 3 && s(R.string.voice_writing_page_unread, 1) in shown() }
            page.deleteAll()
            dialog().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            until("none again") { rows().isEmpty() }
            savedAs("# youmo-voice-writing 1\n")
        } finally {
            VoiceWritingManager.write(emptyList())
        }
    }

    @Test
    @Uat("VO-71")
    fun theSwitchIsTheSetting() {
        val pref = AppPrefs.getInstance().keyboard.voiceUnitSymbols
        try {
            st.open(SettingsRoute.VoiceWriting)
            val sw = views().filterIsInstance<MaterialSwitch>().single()
            assertEquals(s(R.string.voice_unit_symbols), sw.text.toString())
            assertFalse(sw.isChecked)
            sw.performClick()
            idle()
            assertTrue(pref.getValue())
        } finally {
            pref.setValue(false)
        }
    }

    // the keyboard's: read again once the file changed, at a talk's start
    @Test
    @Uat("VO-71", "VO-72")
    fun aTalkWritesAsTheFileAndTheSwitchSayNow() {
        try {
            assertTrue(VoiceWritingManager.rules().isEmpty())
            assertEquals("吃了50mg", talkWrites(true, "吃了50毫克"))
            VoiceWritingManager.write(listOf(Rule("微信", "WeChat")))
            assertEquals("发WeChat", talkWrites(false, "发微信"))
            VoiceWritingManager.write(listOf(Rule("微信", "WeChat"), Rule("克", "g", afterNumber = true)), listOf("坏"))
            assertEquals("发WeChat，5g", talkWrites(false, "发微信，5克"))
            // the user's said over the preset's
            VoiceWritingManager.write(listOf(Rule("毫克", "毫克"), Rule("公斤", "公斤")))
            assertEquals("吃了50毫克，3公斤，跑了5m", talkWrites(true, "吃了50毫克，3公斤，跑了5米"))
        } finally {
            VoiceWritingManager.write(emptyList())
        }
        assertEquals("微信", talkWrites(false, "微信"))
    }

    @Test
    @Uat("VO-72")
    fun aRuleIsEditedAndDeletedInItsDialog() {
        VoiceWritingManager.write(listOf(Rule("微信", "WeChat"), Rule("公斤", "kg")))
        try {
            st.open(SettingsRoute.VoiceWriting)
            until("read") { rows() == listOf("微信 → WeChat", "公斤 → kg") }
            editRow("微信 → WeChat")
            val d = dialog()
            val (saidField, writtenField) = KeyboardHarness.all(d.window!!.decorView).filterIsInstance<EditText>().toList()
            assertEquals("微信" to "WeChat", saidField.text.toString() to writtenField.text.toString())
            // its own said is no other's
            writtenField.setText("Weixin")
            KeyboardHarness.all(d.window!!.decorView).filterIsInstance<CheckBox>().single().isChecked = true
            d.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            idle()
            until("edited") { rows() == listOf("微信 → Weixin\n${s(R.string.voice_writing_after_number_shown)}", "公斤 → kg") }
            editRow("公斤 → kg")
            dialog().getButton(AlertDialog.BUTTON_NEUTRAL).performClick()
            idle()
            until("deleted") { rows() == listOf("微信 → Weixin\n${s(R.string.voice_writing_after_number_shown)}") }
            savedAs("# youmo-voice-writing 1\n微信\tWeixin\t数字后\n")
        } finally {
            VoiceWritingManager.write(emptyList())
        }
    }

    // this build would show none of it and save it all away
    @Test
    @Uat("VO-72")
    fun aLaterVersionsFileIsNotOpened() {
        val later = "# youmo-voice-writing 2\n微信\tWeChat\t{\"new\": 1}\n"
        file().parentFile!!.mkdirs()
        file().writeText(later)
        try {
            st.open(SettingsRoute.VoiceWriting)
            until("left") { st.page !is VoiceWritingFragment }
            assertEquals(s(R.string.voice_writing_newer), ShadowToast.getTextOfLatestToast())
            st.open(SettingsRoute.About)
            assertEquals(later, file().readText())
        } finally {
            file().delete()
        }
    }

    // said on the keyboard once a process, whatever the talks: it stays so till the page is opened
    @Test
    @Uat("VO-72")
    fun theKeyboardSaysOnceWhatDoesNotRead() {
        val said = sayer()
        try {
            VoiceWritingManager.write(listOf(Rule("微信", "WeChat")), listOf("微 信\tx", "空"))
            assertEquals("发WeChat", talkWrites(false, "发微信"))
            VoiceWritingManager.write(listOf(Rule("微信", "WeChat")), listOf("空"))
            VoiceWritingManager.rules()
            shadowOf(Looper.getMainLooper()).idle()
            assertEquals(listOf(s(R.string.voice_writing_unread, 2)), said)

            said.clear()
            file().writeText("# youmo-voice-writing 2\n微信\tWeChat\n")
            assertTrue(VoiceWritingManager.rules().isEmpty())
            // another length: the file's time alone may not tell it changed
            file().writeText("# youmo-voice-writing 1\n微信\tWeChat\n公斤\tkg\n")
            file().setReadable(false)
            assertTrue(VoiceWritingManager.rules().isEmpty())
            shadowOf(Looper.getMainLooper()).idle()
            assertEquals(listOf(s(R.string.voice_writing_newer), s(R.string.voice_writing_unreadable)), said)
        } finally {
            file().setReadable(true)
            EngineNotices.sayer = null
            EngineNotices.forgetToldOnce()
            VoiceWritingManager.write(emptyList())
        }
    }

    // two saves within the file time's grain, of one length: the second read all the same
    @Test
    @Uat("VO-72")
    fun aSaveTheFileTimeMissesIsReadAll() {
        try {
            VoiceWritingManager.write(listOf(Rule("微信", "WeChat")))
            assertEquals("WeChat", talkWrites(false, "微信"))
            val time = file().lastModified()
            VoiceWritingManager.write(listOf(Rule("微信", "WeXhat")))
            file().setLastModified(time)
            assertEquals("WeXhat", talkWrites(false, "微信"))
        } finally {
            VoiceWritingManager.write(emptyList())
        }
    }

    // left, back, edited and left again before the first save went in: the last edit is what stays
    @Test
    @Uat("VO-72")
    fun savesOneAfterAnotherGoInAsMade() {
        VoiceWritingManager.write(listOf(Rule("微信", "WeChat"), Rule("公斤", "kg")))
        val writing = VoiceWritingFragment.write
        val first = CountDownLatch(1)
        val started = AtomicInteger()
        val done = AtomicInteger()
        VoiceWritingFragment.write = { rules, unread ->
            if (started.incrementAndGet() == 1) first.await(10, TimeUnit.SECONDS)
            VoiceWritingManager.write(rules, unread)
            done.incrementAndGet()
        }
        try {
            st.open(SettingsRoute.VoiceWriting)
            until("read") { rows() == listOf("微信 → WeChat", "公斤 → kg") }
            editRow("微信 → WeChat")
            dialog().getButton(AlertDialog.BUTTON_NEUTRAL).performClick()
            idle()
            until("one deleted") { rows() == listOf("公斤 → kg") }
            st.leaveAndReturn()
            editRow("公斤 → kg")
            dialog().getButton(AlertDialog.BUTTON_NEUTRAL).performClick()
            idle()
            until("both deleted") { rows().isEmpty() }
            st.leaveAndReturn()
            first.countDown()
            until("both saved") { done.get() == 2 }
            assertEquals("# youmo-voice-writing 1\n", file().readText())
        } finally {
            first.countDown()
            VoiceWritingFragment.write = writing
            VoiceWritingManager.write(emptyList())
        }
    }

    // nothing edited since: the page still shows what did not go in
    @Test
    @Uat("VO-72")
    fun aSaveThatFailedIsMadeAgainAtTheNextLeave() {
        VoiceWritingManager.write(listOf(Rule("微信", "WeChat"), Rule("公斤", "kg")))
        val writing = VoiceWritingFragment.write
        val tries = AtomicInteger()
        VoiceWritingFragment.write = { rules, unread ->
            if (tries.incrementAndGet() == 1) throw IOException("no room")
            VoiceWritingManager.write(rules, unread)
        }
        try {
            st.open(SettingsRoute.VoiceWriting)
            until("read") { rows() == listOf("微信 → WeChat", "公斤 → kg") }
            editRow("微信 → WeChat")
            dialog().getButton(AlertDialog.BUTTON_NEUTRAL).performClick()
            idle()
            until("deleted") { rows() == listOf("公斤 → kg") }
            st.leaveAndReturn()
            until("the failure told") { ShadowToast.shownToastCount() == 1 }
            savedAs("# youmo-voice-writing 1\n公斤\tkg\n")
            assertEquals(2, tries.get())
        } finally {
            VoiceWritingFragment.write = writing
            VoiceWritingManager.write(emptyList())
        }
    }
}
