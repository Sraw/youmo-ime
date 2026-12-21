/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.os.Looper
import android.os.PersistableBundle
import android.text.InputType
import android.view.View
import android.widget.CheckBox
import android.widget.CompoundButton
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.recyclerview.widget.ItemTouchHelper
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.floatingactionbutton.FloatingActionButton
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.ui.common.DynamicListAdapter
import org.fcitx.fcitx5.android.ui.common.DynamicListTouchCallback
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodListFragment
import org.fcitx.fcitx5.android.until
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
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import java.time.Duration

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ImeSwitchUatTest {

    @get:Rule
    val prefs = PrefsRule()

    // made in the test, after PrefsRule's reset: the service makes the shared quick switch, which takes the previous
    // input method from the prefs an earlier test in this JVM left, and writes only when it differs from that
    private val harness = lazy {
        KeyboardHarness().apply {
            api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH)
            api.enabledIme = api.availableIme
        }
    }
    private val h by harness

    @After
    fun close() {
        if (harness.isInitialized()) h.close()
    }

    private fun told() = h.emit(HostEvent.InputMethodChanged(h.api.inputMethodEntryCached))

    @Test
    @Uat("SET-08")
    fun theGlobeKeyGoesRoundAndTheSpaceSays() {
        h.start()
        assertTrue(h.texts().toString(), "Pinyin" in h.texts())
        h.tap(h.describedKey(h.service.getString(R.string.a11y_key_switch_language)))
        told()
        assertEquals(KeyboardHarness.ENGLISH.uniqueName, h.api.inputMethodEntryCached.uniqueName)
        val english = h.texts()
        assertTrue(english.toString(), "English" in english && "q" in english && "m" in english)
        h.tap(h.describedKey(h.service.getString(R.string.a11y_key_switch_language)))
        told()
        assertTrue(h.texts().toString(), "Pinyin" in h.texts())
    }

    @Test
    @Uat("PR-08")
    fun aSensitiveClipIsShownAsDots() {
        h.start()
        val clip = ClipData.newPlainText("", "mima1234").apply {
            description.extras = PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }
        }
        h.service.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
        h.waitFor("stored") { org.fcitx.fcitx5.android.data.clipboard.ClipboardManager.lastEntry?.text == "mima1234" }
        h.start()
        fun all() = KeyboardHarness.all(h.service.window.window!!.decorView).filterIsInstance<TextView>().map { it.text.toString() }.toList()
        // the bar takes the clip a looper turn or more after the field starts under load
        h.waitFor("dots on the bar") { all().any { "•" in it } }
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.tap(h.described(h.service.getString(R.string.clipboard)))
        h.waitFor("listed") {
            h.relayout()
            all().any { it.startsWith("•") && h.texts(h.inputView).contains(it) }
        }
        assertFalse(all().toString(), all().any { "mima1234" in it })
        h.capture("ImeSwitchUatTest/clipboard_sensitive")
    }

    private val wubi = InputMethodEntry(InputMethodCatalog.WUBI, "五笔", "", "五", "zh_CN")
    private val shuangpin = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN")

    private fun imPage(enabled: Array<InputMethodEntry>, edit: SettingsHarness.(RecyclerView) -> Unit): Array<InputMethodEntry> =
        SettingsHarness().use { st ->
            st.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi, shuangpin)
            st.api.enabledIme = enabled
            st.activity
            st.open(SettingsRoute.InputMethodList)
            fun list() = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<RecyclerView>().firstOrNull { it.adapter is DynamicListAdapter<*> && it.childCount > 0 }
            until("list", step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }) { list() != null }
            st.edit(list()!!)
            st.idle()
            st.api.enabledIme
        }

    private fun rows(list: RecyclerView) = (0 until list.childCount).map { list.getChildAt(it) }.sortedBy { it.top }
        .map { r -> KeyboardHarness.all(r).filterIsInstance<TextView>().first { it !is CheckBox && it.text.isNotEmpty() }.text.toString() }

    private fun name(e: InputMethodEntry) = InputMethodNames.of(h.service, e)

    private fun globeRound(enabled: Array<InputMethodEntry>, times: Int): List<String> {
        h.api.enabledIme = enabled
        h.start()
        val names = enabled.map(::name)
        fun spaceSays() = names.single { it in h.texts() }
        val said = mutableListOf(spaceSays())
        repeat(times) {
            h.tap(h.describedKey(h.service.getString(R.string.a11y_key_switch_language)))
            told()
            said += spaceSays()
        }
        return said
    }

    @Test
    @Uat("SET-05")
    fun draggedFirstTheGlobeKeyGoesInTheNewOrder() {
        h.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi)
        val saved = imPage(arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi)) { list ->
            val row = list.getChildAt(2)
            val handle = KeyboardHarness.all(row).first { it !is TextView && it.isShown && it.isLongClickable }
            assertTrue(handle.performLongClick())
            // what ItemTouchHelper calls as the held row crosses one: Robolectric's looper never settles under its own move events
            val callback = DynamicListTouchCallback(activity, list.adapter as DynamicListAdapter<InputMethodEntry>)
            for (to in 1 downTo 0) {
                callback.onMove(list, list.findViewHolderForAdapterPosition(to + 1)!!, list.findViewHolderForAdapterPosition(to)!!)
                idle()
            }
            callback.onSelectedChanged(null, ItemTouchHelper.ACTION_STATE_IDLE)
            idle()
            assertEquals(listOf(wubi, KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH).map(::name), rows(list))
        }
        assertEquals(listOf(wubi, KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH).map { it.uniqueName }, saved.map { it.uniqueName })
        h.api.availableIme = saved
        val said = globeRound(saved, 3)
        assertEquals(listOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi, KeyboardHarness.PINYIN).map(::name), said)
    }

    @Test
    @Uat("SET-06")
    fun aDeletedInputMethodIsNoLongerGoneRoundTo() {
        val saved = imPage(arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, shuangpin)) { list ->
            val menu = shadowOf(activity).optionsMenu
            fun item(title: Int) = (0 until menu.size()).map(menu::getItem).first { it.title.toString() == s(title) }
            item(R.string.edit).let { it.javaClass.getMethod("invoke").invoke(it) }
            idle()
            val row = (0 until list.childCount).map(list::getChildAt).first { r -> KeyboardHarness.all(r).filterIsInstance<TextView>().any { it.text.toString() == name(shuangpin) } }
            KeyboardHarness.all(row).filterIsInstance<CheckBox>().first { it.visibility == View.VISIBLE }.performClick()
            idle()
            item(R.string.delete).let { it.javaClass.getMethod("invoke").invoke(it) }
            idle()
            assertTrue(rows(list).toString(), name(shuangpin) !in rows(list) && rows(list).size == 2)
        }
        assertEquals(listOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH).map { it.uniqueName }, saved.map { it.uniqueName })
        h.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, shuangpin)
        val said = globeRound(saved, 3)
        assertEquals(listOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH).map(::name), said)
    }

    private fun globe(pauseMs: Long): String {
        h.after(pauseMs)
        h.tap(h.describedKey(h.service.getString(R.string.a11y_key_switch_language)))
        told()
        return h.api.inputMethodEntryCached.uniqueName
    }

    @Test
    @Uat("SET-26")
    fun afterAPauseTheGlobeKeyGoesBackToTheOneUsedBefore() {
        h.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi)
        h.api.enabledIme = h.api.availableIme
        h.start()
        val (pinyin, english, five) = listOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi).map { it.uniqueName }
        // in a row: down the list, so every one is reached
        assertEquals(listOf(english, five), listOf(globe(100), globe(300)))
        // a pause: back to where the run began, English passed through not counted
        assertEquals(listOf(pinyin, five, pinyin), listOf(globe(2000), globe(2000), globe(2000)))
        // back, then on at once: down the list from where it began past the one gone back to, a new one each press
        assertEquals(listOf(five, english, pinyin), listOf(globe(2000), globe(300), globe(300)))
        assertEquals(five, AppPrefs.getInstance().internal.lastOtherInputMethod.getValue())
        // off: the list's order every time
        prefs.set(AppPrefs.getInstance().internal.quickSwitchInputMethods, false)
        assertEquals(listOf(english, five), listOf(globe(2000), globe(2000)))
    }

    @Test
    @Uat("SET-26")
    fun aPasswordFieldsEnglishIsNotTheOneGoneBackTo() {
        h.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi)
        h.api.enabledIme = h.api.availableIme
        h.start()
        val (pinyin, five) = listOf(KeyboardHarness.PINYIN, wubi).map { it.uniqueName }
        assertEquals(five, listOf(globe(100), globe(300)).last())
        // the host's English in a password field, told again under the next field's flags as it is left, then 五笔
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
        h.start()
        h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
        h.emit(HostEvent.InputMethodChanged(wubi))
        assertEquals(pinyin, AppPrefs.getInstance().internal.lastOtherInputMethod.getValue())
        assertEquals(pinyin, globe(2000))
    }

    @Test
    @Uat("SET-27")
    fun theInputMethodsPageHasTheSwitchAndSaysWhatEachIs() = SettingsHarness().use { st ->
        st.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi, shuangpin)
        st.api.enabledIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH)
        st.activity
        st.open(SettingsRoute.InputMethodList)
        fun all() = KeyboardHarness.all(st.activity.window.decorView)
        until("page", step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }) { all().any { it.tag == InputMethodListFragment.QUICK_SWITCH } }
        val switch = all().first { it.tag == InputMethodListFragment.QUICK_SWITCH } as CompoundButton
        assertTrue(switch.isChecked)
        assertTrue(all().filterIsInstance<TextView>().any { it.text.toString() == st.s(R.string.quick_switch_input_methods_summary) })
        switch.performClick()
        st.idle()
        assertFalse(AppPrefs.getInstance().internal.quickSwitchInputMethods.getValue())
        all().filterIsInstance<FloatingActionButton>().first { it.isShown }.performClick()
        st.idle()
        val dialog = ShadowDialog.getLatestDialog() as AlertDialog
        val items = (0 until dialog.listView.adapter.count).map { dialog.listView.adapter.getItem(it).toString() }
        assertTrue(items.toString(), items.any { name(wubi) in it && st.s(R.string.im_wubi_about) in it })
    }
}

