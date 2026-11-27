/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.net.Uri
import android.os.Looper
import android.widget.CheckBox
import android.widget.EditText
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.floatingactionbutton.FloatingActionButton
import com.google.android.material.materialswitch.MaterialSwitch
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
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
import org.fcitx.fcitx5.android.until as waitUntil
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
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.time.Duration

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
            assertTrue(said(sure), s(R.string.voice_writing_delete_all, 3) in said(sure))
            sure.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            idle()
            until("none") { rows().isEmpty() }
            // the lines that did not read go with them
            assertFalse(shown().toString(), s(R.string.voice_writing_page_unread, 1) in shown())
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
            assertTrue(VoiceWritingManager.writing(false).isEmpty)
            assertEquals("吃了50mg", VoiceWritingManager.writing(true).write("吃了50毫克"))
            VoiceWritingManager.write(listOf(Rule("微信", "WeChat")))
            assertEquals("发WeChat", VoiceWritingManager.writing(false).write("发微信"))
            VoiceWritingManager.write(listOf(Rule("微信", "WeChat"), Rule("克", "g", afterNumber = true)), listOf("坏"))
            val both = VoiceWritingManager.writing(false)
            assertEquals("发WeChat，5g", both.write("发微信，5克"))
            // the user's said over the preset's
            VoiceWritingManager.write(listOf(Rule("毫克", "毫克"), Rule("公斤", "公斤")))
            assertEquals("吃了50毫克，3公斤，跑了5m", VoiceWritingManager.writing(true).write("吃了50毫克，3公斤，跑了5米"))
        } finally {
            VoiceWritingManager.write(emptyList())
        }
        assertEquals(VoiceWriting.NONE.write("微信"), VoiceWritingManager.writing(false).write("微信"))
    }
}
