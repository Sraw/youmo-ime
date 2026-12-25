/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.widget.EditText
import android.widget.ListView
import android.widget.TextView
import androidx.annotation.StringRes
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustSchemes
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowToast

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ShuangpinSchemesFragmentTest {

    private val api = FakeHostApi()
    private val st = SettingsHarness(api)
    private val dir = ShuangpinNames.dir(RuntimeEnvironment.getApplication())

    private val page get() = st.page as ShuangpinSchemesFragment
    private val asking: AlertDialog get() = page.asking!!
    private val telling get() = page.telling?.takeIf { it.isShowing }
    private val chosen get() = runBlocking { api.imOptions(InputMethodCatalog.SHUANGPIN) }?.get(EngineSettings.SHUANGPIN_PROFILE)

    @Before
    fun open() {
        dir.resolve("shuangpin").deleteRecursively()
        runBlocking { api.setImOptions(InputMethodCatalog.SHUANGPIN, mapOf(EngineSettings.SHUANGPIN_PROFILE to EngineSettings.XIAOHE)) }
        st.open(SettingsRoute.ShuangpinSchemes())
        waitFor { page.rows.size == BUILT_IN }
    }

    @After
    fun close() {
        st.close()
        dir.resolve("shuangpin").deleteRecursively()
    }

    private fun waitFor(done: () -> Boolean) = until("such page", state = { st.texts() }) {
        st.idle()
        done()
    }

    private fun press(which: Int) {
        asking.getButton(which).performClick()
        st.idle()
    }

    private fun pick(title: Int) {
        val list: ListView = asking.listView
        val at = (0 until list.adapter.count).first { list.adapter.getItem(it) == st.s(title) }
        list.performItemClick(null, at, at.toLong())
        st.idle()
    }

    // what is told, under its title, and let go of
    private fun told(@StringRes title: Int): String {
        waitFor { telling != null }
        val views = KeyboardHarness.all(telling!!.window!!.decorView).filterIsInstance<TextView>().map { it.text.toString() }.toList()
        assertTrue(views.toString(), st.s(title) in views)
        val said = telling!!.findViewById<TextView>(android.R.id.message).text.toString()
        telling!!.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        st.idle()
        return said
    }

    private fun asked(ok: Int) = page.asking?.takeIf { it.isShowing }?.getButton(AlertDialog.BUTTON_POSITIVE)?.text == st.s(ok)

    private fun edit(row: RustSchemes.Row) {
        page.menu(row)
        pick(R.string.scheme_edit)
        waitFor { asked(R.string.scheme_save) }
    }

    private fun paste(text: String) {
        page.add()
        pick(R.string.scheme_add_paste)
        waitFor { asked(android.R.string.ok) }
        box().setText(text)
    }

    private fun box() = KeyboardHarness.all(asking.window!!.decorView).filterIsInstance<EditText>().first()

    private fun own() = page.rows.filter { it.own }

    /** A ready-made one as a stranger's file: no id, no copy of the app's own. */
    private fun mine(): ByteArray {
        val ready = RustSchemes.readyMade(dir).first().stored
        val id = RustSchemes.addReady(dir, ready).id
        val text = RustSchemes.text(dir, id)!!
        RustSchemes.delete(dir, id)
        return text.lines().filterNot { it.startsWith("编号=") }.joinToString("\n").toByteArray()
    }

    private fun imported(use: Boolean, file: ByteArray = mine()): RustSchemes.Row {
        page.look(file, "群友的.txt")
        waitFor { page.asking?.getButton(AlertDialog.BUTTON_POSITIVE)?.text == st.s(R.string.scheme_import) }
        box().setText("我的方案")
        press(AlertDialog.BUTTON_POSITIVE)
        waitFor { own().size == 1 && asking.getButton(AlertDialog.BUTTON_POSITIVE)?.text == st.s(R.string.scheme_use) }
        press(if (use) AlertDialog.BUTTON_POSITIVE else AlertDialog.BUTTON_NEGATIVE)
        if (use) waitFor { own().single().inUse }
        return own().single()
    }

    @Test
    @Uat("SP-113")
    fun aFileIsShownNamedKeptAndChosen() {
        val row = imported(use = true)
        assertEquals("我的方案" to row.stored, row.name to chosen)
        assertTrue(st.texts().containsAll(listOf("我的方案", st.s(R.string.scheme_in_use), st.s(R.string.shuangpin_xiaohe))))
    }

    @Test
    @Uat("SP-117")
    fun whatIsNoSchemeSaysWhyAndNothingIsKept() {
        page.look("你好 ni'hao".toByteArray(), "词库.txt")
        assertTrue(told(R.string.scheme_import_failed).isNotEmpty())
        assertEquals(BUILT_IN, RustSchemes.rows(dir, EngineSettings.XIAOHE).size)
        assertEquals(EngineSettings.XIAOHE, chosen)
    }

    @Test
    @Uat("SP-123")
    fun oneInUseDeletedGoesBackToXiaohe() {
        val row = imported(use = true)
        page.menu(row)
        pick(R.string.delete)
        press(AlertDialog.BUTTON_NEGATIVE)
        assertEquals("asked first", row.stored, chosen)
        page.menu(row)
        pick(R.string.delete)
        press(AlertDialog.BUTTON_POSITIVE)
        waitFor { page.rows.size == BUILT_IN }
        assertEquals(EngineSettings.XIAOHE, chosen)
    }

    // one that can be added again: still the setting's as it went, the next listing would add it back as it was
    @Test
    @Uat("SP-123")
    fun aReadyMadeOneInUseDeletedIsGoneWithItsEdits() {
        val id = RustSchemes.addReady(dir, "Sogou").id
        RustSchemes.rename(dir, id, "我的搜狗")
        runBlocking { api.setImOptions(InputMethodCatalog.SHUANGPIN, mapOf(EngineSettings.SHUANGPIN_PROFILE to id)) }
        st.recreate()
        waitFor { own().singleOrNull()?.inUse == true }
        page.menu(own().single())
        pick(R.string.delete)
        press(AlertDialog.BUTTON_POSITIVE)
        waitFor { page.rows.size == BUILT_IN }
        assertEquals(EngineSettings.XIAOHE, chosen)
        assertTrue(RustSchemes.readyMade(dir).any { it.stored == id })
        assertEquals("搜狗", RustSchemes.addReady(dir, id).let { RustSchemes.nameOf(dir, it.id) })
    }

    @Test
    @Uat("SP-117")
    fun aMistakeInWhatWasPastedKeepsIt() {
        paste("什么也不是")
        press(AlertDialog.BUTTON_POSITIVE)
        assertTrue(told(R.string.scheme_import_failed).isNotEmpty())
        assertTrue(asking.isShowing)
        assertEquals("什么也不是", box().text.toString())
        box().setText(String(mine()))
        press(AlertDialog.BUTTON_POSITIVE)
        waitFor { asked(R.string.scheme_import) }
    }

    // a rotation or the dark mode
    @Test
    fun whatIsTypedAndAskedOutlivesThePageMadeAgain() {
        paste("ch=i")
        st.recreate()
        waitFor { asked(android.R.string.ok) }
        assertEquals("ch=i", box().text.toString())
        press(AlertDialog.BUTTON_NEGATIVE)
        st.recreate()
        waitFor { page.rows.size == BUILT_IN }
        assertNull("closed, it stays so", page.asking)

        page.look(mine(), "群友的.txt")
        waitFor { asked(R.string.scheme_import) }
        box().setText("我的方案")
        st.recreate()
        waitFor { asked(R.string.scheme_import) }
        assertEquals("我的方案", box().text.toString())
        press(AlertDialog.BUTTON_POSITIVE)
        waitFor { own().size == 1 && asked(R.string.scheme_use) }
        press(AlertDialog.BUTTON_NEGATIVE)

        edit(own().single())
        val typed = box().text.toString() + "shi=ab\n"
        box().setText(typed)
        st.recreate()
        waitFor { asked(R.string.scheme_save) }
        assertEquals(typed, box().text.toString())
    }

    @Test
    @Uat("SP-125")
    fun aFileOpenedFromAnotherAppIsAskedAboutAgainWithThePageMadeAgain() {
        val (file, uri) = mine() to Uri.parse("content://files/群友的.youmosp")
        shadowOf(st.activity.contentResolver).registerInputStreamSupplier(uri) { file.inputStream() }
        st.open(SettingsRoute.ShuangpinSchemes(uri.toString()))
        waitFor { asked(R.string.scheme_import) }
        st.recreate()
        waitFor { asked(R.string.scheme_import) }
        press(AlertDialog.BUTTON_NEGATIVE)
        st.recreate()
        waitFor { page.rows.size == BUILT_IN }
        assertNull("answered, it is not asked again", page.asking)
    }

    // in the page's language, as the questions around it
    @Test
    @Uat("SP-120")
    fun theQuestionOfReplacingIsInThePagesLanguage() {
        val file = mine()
        val row = imported(use = false, file)
        fun notes() = KeyboardHarness.all(asking.window!!.decorView).filterIsInstance<TextView>().map { it.text.toString() }.toList()
        page.look(file, "")
        waitFor { asked(R.string.scheme_replace) }
        assertTrue(notes().toString(), st.s(R.string.scheme_twin_same, "我的方案") in notes())
        val moved = RustSchemes.text(dir, row.stored)!!.lines().toMutableList()
        moved.add(moved.indexOfFirst { it.startsWith("ang=") }, "ang=Q")
        page.look(moved.joinToString("\n").toByteArray(), "")
        waitFor { asked(R.string.scheme_replace) && st.s(R.string.scheme_twin_other, "我的方案") in notes() }
    }

    @Test
    @Uat("SP-119")
    fun whatFailsOrIsLeftOutIsSaidUnderItsOwnTitle() {
        val row = imported(use = false)
        page.menu(row)
        pick(R.string.scheme_rename)
        waitFor { asked(android.R.string.ok) }
        RustSchemes.delete(dir, row.stored)
        press(AlertDialog.BUTTON_POSITIVE)
        assertTrue(told(R.string.scheme_save_failed).isNotEmpty())
        press(AlertDialog.BUTTON_NEGATIVE)
        val again = imported(use = false)
        edit(again)
        box().append("shi=i\n")
        press(AlertDialog.BUTTON_POSITIVE)
        assertTrue(told(R.string.scheme_saved).contains("shi 的键不对"))
    }

    // the engine and the keyboards read a file again only when told: the same setting written again tells them
    @Test
    @Uat("SP-119")
    fun oneInUseEditedIsReadAgainAndAMistakeKeepsWhatWasTyped() {
        val row = imported(use = true)
        val told = api.calls.count { it.startsWith("setImOptions") }
        edit(row)
        val was = box().text.toString()
        box().setText("什么也不是")
        press(AlertDialog.BUTTON_POSITIVE)
        assertTrue(told(R.string.scheme_save_failed).isNotEmpty())
        assertTrue(asking.isShowing)
        assertEquals("什么也不是", box().text.toString())
        box().setText(was)
        press(AlertDialog.BUTTON_POSITIVE)
        waitFor { api.calls.count { it.startsWith("setImOptions") } == told + 1 }
        assertEquals(row.stored, chosen)
    }

    @Test
    fun oneDeletedWhileTheSaverWasOpenIsSaidGone() {
        val row = imported(use = false)
        page.menu(row)
        pick(R.string.scheme_save_file)
        // the guide the app starts on its first run may come first
        var saver = shadowOf(st.activity).nextStartedActivityForResult
        until("the saver", { saver?.intent }, step = { st.idle(); saver = shadowOf(st.activity).nextStartedActivityForResult }) {
            saver?.intent?.action == Intent.ACTION_CREATE_DOCUMENT
        }
        RustSchemes.delete(ShuangpinNames.dir(st.activity), row.stored)
        st.activity.activityResultRegistry.dispatchResult(saver!!.requestCode, Activity.RESULT_OK, Intent().setData(Uri.parse("content://saver/s")))
        until("said", { ShadowToast.getTextOfLatestToast() }, step = st::idle) { ShadowToast.getTextOfLatestToast() == st.s(R.string.scheme_export_gone) }
    }

    private companion object {
        const val BUILT_IN = 5
    }
}
