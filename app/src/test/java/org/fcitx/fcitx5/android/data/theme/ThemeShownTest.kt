/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import android.content.DialogInterface
import android.content.res.Configuration
import android.os.Looper
import android.view.ContextThemeWrapper
import androidx.appcompat.app.AlertDialog
import androidx.core.content.edit
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.ui.common.ThemeSelectPreference
import org.fcitx.fcitx5.android.utils.appContext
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
import org.robolectric.shadows.ShadowDialog
import java.io.File

/** The version an imported pair is shown in: youmo-themes' rule (shown.tsv), and what keeps or loses the user's choice. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ThemeShownTest : ThemePackFixture() {

    private val prefs = ThemeManager.prefs
    private val sp = PreferenceManager.getDefaultSharedPreferences(appContext)
    private val slots = listOf(prefs.lightModeTheme, prefs.darkModeTheme, prefs.normalModeTheme)
    private lateinit var before: List<Theme>

    @Before
    fun slotsBefore() {
        before = slots.map { it.getValue() }
    }

    @After
    fun slotsBack() {
        slots.zip(before).forEach { (slot, theme) -> slot.setValue(theme) }
        ThemeManager.onSystemPlatteChange(appContext.resources.configuration)
    }

    private fun system(dark: Boolean) = ThemeManager.onSystemPlatteChange(
        Configuration(appContext.resources.configuration).apply {
            uiMode = (uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()) or
                if (dark) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO
        },
    )

    private fun shown(dark: Boolean): String {
        system(dark)
        return ThemeManager.activeTheme.name
    }

    // as 0.8.0 wrote it
    private fun chosenBefore(slot: ManagedThemePreference, name: String) = sp.edit {
        putString(slot.key, name)
        remove(slot.kept.key)
    }

    // its light version alone
    private fun day(name: String = "mine") = xml(name).replace("variants=\"light dark\"", "variants=\"light\"")
        .replace(Regex("<colors variant=\"dark\">.*?</colors>", RegexOption.DOT_MATCHES_ALL), "")

    @Test
    fun aThemeIsShownInTheVersionRustShowsItIn() {
        placed(zip("theme.xml" to xml("pair")))
        placed(zip("theme.xml" to day("day")))
        val rows = File("../lib/engine-rs/themes/tests/shown.tsv").readLines().filter { !it.startsWith("#") }
        for (row in rows) {
            val (follow, slot, kept) = row.split('\t')
            val (system, id, version) = row.split('\t').drop(3)
            val dark = system == "dark"
            prefs.followSystemDayNightTheme.setValue(follow == "on")
            slots.forEach { it.setValue(ThemeManager.builtin("material#dark")) }
            val used = if (follow == "off") prefs.normalModeTheme else if (dark) prefs.darkModeTheme else prefs.lightModeTheme
            val name = slot.removePrefix("user:").replace("suya", "素雅")
            chosenBefore(used, name)
            sp.edit { putBoolean(used.kept.key, kept == "kept") }
            system(dark)
            val shown = ThemeManager.activeTheme as Theme.Versioned
            assertEquals(row, id.replace("suya", "素雅") to version, shown.file to if (shown.isDark) "dark" else "light")
        }
        assertEquals(19, rows.size)
    }

    @Test
    @Uat("ST-83")
    fun theVersionChosenOnTheCardStaysAndFollowingIsTurnedOnAgain() {
        val (light, dark) = placed(sample())
        // an install that had it: it follows
        chosenBefore(prefs.normalModeTheme, "mine#dark")
        assertEquals("mine#light", shown(dark = false))
        var told = 0
        val listener = ThemeManager.OnThemeChangeListener { told++ }
        ThemeManager.addOnChangedListener(listener)
        // the version its setting names already
        ThemeManager.setNormalModeTheme(dark)
        ThemeManager.removeOnChangedListener(listener)
        assertEquals(1, told)
        assertEquals("mine#dark", shown(dark = false))
        prefs.lightModeTheme.setValue(light)
        prefs.darkModeTheme.setValue(dark)
        prefs.followSystemDayNightTheme.setValue(true)
        assertEquals("mine#light", ThemeManager.activeTheme.name)
        assertEquals("mine#dark", shown(dark = true))
    }

    @Test
    fun theVersionPickedInASlotsDialogStays() {
        placed(sample())
        prefs.followSystemDayNightTheme.setValue(true)
        chosenBefore(prefs.lightModeTheme, "mine#dark")
        assertEquals("mine#light", shown(dark = false))
        val ctx = ContextThemeWrapper(appContext, R.style.Theme_FcitxAppTheme)
        val row = ThemeSelectPreference(ctx, prefs.lightModeTheme.defaultValue).apply { key = prefs.lightModeTheme.key }
        PreferenceManager(ctx).createPreferenceScreen(ctx).addPreference(row)
        // opens on the version the setting names
        row.performClick()
        (ShadowDialog.getLatestDialog() as AlertDialog).getButton(DialogInterface.BUTTON_POSITIVE).performClick()
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals("mine#dark", ThemeManager.activeTheme.name)
    }

    @Test
    fun deletedAndImportedAgainItIsShownAsChosen() {
        val (_, dark) = placed(sample())
        ThemeManager.setNormalModeTheme(dark)
        assertTrue(ThemeManager.deleteTheme(dark))
        assertEquals("pixel#dark", shown(dark = false))
        placed(sample())
        assertEquals("mine#dark", shown(dark = false))
    }

    @Test
    fun replacedByOneVersionAndByTwoAgainItIsShownAsChosen() {
        val (light, dark) = placed(sample())
        ThemeManager.setNormalModeTheme(dark)
        prefs.lightModeTheme.setValue(light)
        prefs.darkModeTheme.setValue(dark)
        placed(zip("theme.xml" to day()))
        assertEquals(listOf("mine", "mine", "mine"), slots.map { it.getValue().name })
        assertEquals("mine", shown(dark = true))
        placed(sample())
        assertEquals("mine#dark", shown(dark = false))
        assertEquals("mine#dark", shown(dark = true))
    }

    @Test
    fun putBackToTheDefaultNoVersionIsTheUsers() {
        val (light, dark) = placed(sample())
        ThemeManager.setNormalModeTheme(dark)
        prefs.lightModeTheme.setValue(light)
        ThemeManager.packCrashed("mine")
        assertFalse(listOf(prefs.lightModeTheme, prefs.normalModeTheme).any { sp.contains(it.key) || sp.contains(it.kept.key) })
    }
}
