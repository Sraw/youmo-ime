/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import android.app.AlertDialog
import android.widget.EditText
import android.widget.ListView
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
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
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

    private fun imported(use: Boolean): RustSchemes.Row {
        page.look(mine(), "群友的.txt")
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
        waitFor { page.asking != null }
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

    // the engine and the keyboards read a file again only when told: the same setting written again tells them
    @Test
    @Uat("SP-119")
    fun oneInUseEditedIsReadAgainAndAMistakeKeepsWhatWasTyped() {
        val row = imported(use = true)
        val told = api.calls.count { it.startsWith("setImOptions") }
        page.menu(row)
        pick(R.string.scheme_edit)
        waitFor { asking.getButton(AlertDialog.BUTTON_POSITIVE)?.text == st.s(R.string.scheme_save) }
        val was = box().text.toString()
        box().setText("什么也不是")
        press(AlertDialog.BUTTON_POSITIVE)
        waitFor { ShadowToast.getLatestToast() != null }
        assertTrue(asking.isShowing)
        assertEquals("什么也不是", box().text.toString())
        box().setText(was)
        press(AlertDialog.BUTTON_POSITIVE)
        waitFor { api.calls.count { it.startsWith("setImOptions") } == told + 1 }
        assertEquals(row.stored, chosen)
    }

    private companion object {
        const val BUILT_IN = 5
    }
}
