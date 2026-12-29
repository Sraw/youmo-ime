/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import androidx.preference.ListPreference
import androidx.preference.PreferenceCategory
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.PhoneSettings
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.forgetTheTestsLayouts
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.theme.BoardStylesFragment
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class BoardStylesPageTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val folder = TemporaryFolder()

    private val keys get() = AppPrefs.getInstance().keyboard
    private val dir by lazy { File(folder.root, "layouts").apply { mkdirs() } }
    private val dirWas = CustomKeyboards.dir
    private var settings: SettingsHarness? = null

    @Before
    fun theTestsFolder() {
        CustomKeyboards.dir = { dir }
        prefs.setStyle(KeyboardStyle.NORMAL)
    }

    @After
    fun close() {
        settings?.close()
        ThemeManager.prefs.boardStyles.setValue("")
        keys.keyboardLayoutsOffered.setValue("")
        forgetTheTestsLayouts(dirWas)
    }

    private fun layout(id: String, name: String, more: String = "") {
        val text = BuiltInLayouts(appContext).text("nine")!!
            .replaceFirst("id=\"nine\"", "id=\"$id\" based-on=\"nine\"$more").replaceFirst(Regex(" name=\"[^\"]*\""), " name=\"$name\"")
        File(dir, "$id.xml").writeText(text)
        CustomKeyboards.forget(id)
    }

    @Test
    @Uat("LS-88")
    fun theAppsBoardsThenTheUsersAnInputMethodHas() {
        layout("mine", "17 键")
        layout("whole", "整块", " on-split=\"none\"")
        layout("unused", "没用的")
        keys.keyboardLayoutsOffered.setValue("@1\npinyin mine whole")
        prefs.set(keys.pinyinKeyboard, PinyinKeyboard.NineKeys)
        val st = SettingsHarness().also { settings = it }.apply { api.enabledIme = arrayOf(KeyboardHarness.PINYIN) }
        st.open(SettingsRoute.Theme)
        st.tab(1)
        st.pref(R.string.board_styles).performClick()
        st.idle()
        assertTrue(st.page is BoardStylesFragment)
        val groups = st.preferences().filterIsInstance<PreferenceCategory>()
        val titles = groups.map { it.title.toString() }
        assertEquals(listOf("26 键", "九键", "14 键", "18 键", "乱序17", "笔画", "注音全键盘", "注音九键", "17 键（自定义）", "整块（自定义）"), titles.map { it.removeSuffix("（在用）") })
        assertTrue(titles.toString(), "九键（在用）" in titles)
        val turned = groups[1].getPreference(1) as ListPreference
        assertEquals("跟着总的设置（普通）", turned.summary.toString())
        assertTrue(st.preferences().any { it.summary?.toString() == "这个布局不分体" })
        assertFalse(KeyboardStyles.splitDockOffered(appContext))
        if (turned.callChangeListener("split")) turned.value = "split"
        assertEquals("分体", turned.summary.toString())
        assertEquals(true, KeyboardStyles.own(landscape = true, "nine"))
        assertNull(KeyboardStyles.own(landscape = false, "nine"))
        assertTrue(KeyboardStyles.splitDockOffered(appContext))
    }

    @Test
    @Uat("LS-88")
    fun aBackupBringsEachBoardsOwnBack() {
        layout("mine", "17 键")
        KeyboardStyles.setOwn(landscape = true, "nine", true)
        KeyboardStyles.setOwn(landscape = false, "mine", false)
        val phone = PhoneSettings(PreferenceManager.getDefaultSharedPreferences(appContext), folder.newFolder("config"))
        val carried = phone.carried().settingsJson
        ThemeManager.prefs.boardStyles.setValue("")
        phone.writeSettings(carried)
        assertEquals(true to false, KeyboardStyles.own(landscape = true, "nine") to KeyboardStyles.own(landscape = false, "mine"))
        // 0.7.3's has none: what is here stays
        phone.writeSettings("""{"v":1,"values":{}}""")
        assertEquals(true, KeyboardStyles.own(landscape = true, "nine"))
    }
}
