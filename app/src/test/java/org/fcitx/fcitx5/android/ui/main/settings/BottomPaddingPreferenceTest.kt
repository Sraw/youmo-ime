/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.view.ContextThemeWrapper
import android.view.View
import android.view.ViewGroup
import android.widget.SeekBar
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.core.view.ViewCompat
import androidx.core.view.children
import androidx.core.widget.NestedScrollView
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceUi
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog
import splitties.dimensions.dp

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class BottomPaddingPreferenceTest {

    @get:Rule
    val prefs = PrefsRule()

    private val app get() = RuntimeEnvironment.getApplication()
    private val keyboard get() = AppPrefs.getInstance().keyboard
    private val tried = mutableListOf<Pair<Int, Int>?>()

    @Before
    fun threeButtons() {
        KeyboardArea.forgetDisplay()
        KeyboardArea.navReported(app, app.dp(48))
    }

    @After
    fun forgotten() = KeyboardArea.forgetDisplay()

    // as a page opens it: read from what is stored
    private fun row() = ThemeManager.prefs.managedPreferencesUi.filterIsInstance<ManagedPreferenceUi.BottomPadding>().single()
        .createUi(ContextThemeWrapper(app, R.style.Theme_FcitxAppTheme)).apply {
            onTry = { tried += it }
            // on a screen it reads what is stored
            PreferenceManager(app).createPreferenceScreen(app).addPreference(this)
        }

    private fun stored() = listOf(keyboard.keyboardBottomPadding, keyboard.keyboardBottomPaddingLandscape, keyboard.keyboardBottomFlush).map { it.getValue() } +
        keyboard.keyboardBottomPaddingFollowTheme.getValue()

    private fun bars(v: View): List<SeekBar> = if (v is SeekBar) listOf(v) else (v as? ViewGroup)?.let { g -> (0 until g.childCount).flatMap { bars(g.getChildAt(it)) } }.orEmpty()

    private fun dialog() = ShadowDialog.getLatestDialog() as AlertDialog

    private fun press(button: Int) {
        dialog().getButton(button).performClick()
        shadowOf(app.mainLooper).idle()
    }

    @Test
    @Uat("ST-402")
    fun theSlidersStartAtTodaysPlaceAndWriteOnlyOnOk() {
        val row = row()
        assertEquals(listOf("跟随主题", "贴底", "自己调"), row.entries.map { it.toString() })
        val before = stored()
        assertFalse(row.callChangeListener("2"))
        val (upright, turned) = bars(dialog().window!!.decorView)
        assertEquals(48, upright.progress)
        val content = upright.parent as View
        content.measure(View.MeasureSpec.makeMeasureSpec(app.dp(320), View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(app.dp(800), View.MeasureSpec.AT_MOST))
        content.layout(0, 0, content.measuredWidth, content.measuredHeight)
        assertTrue("${content.height} px", upright.top > 0 && turned.top > upright.bottom && turned.bottom <= content.height && content.height < app.dp(400))
        upright.progress = 70
        assertEquals(70 to turned.progress, tried.last())
        press(AlertDialog.BUTTON_NEGATIVE)
        assertEquals("nothing kept", before, stored())
        assertEquals(null, tried.last())
        assertFalse(row.callChangeListener("2"))
        bars(dialog().window!!.decorView).let { (a, b) -> a.progress = 70; b.progress = 30 }
        press(AlertDialog.BUTTON_POSITIVE)
        assertEquals(listOf(70, 30, 1, false), stored())
        assertEquals("2", row.value)
        assertTrue("${row.summary}", row.summary!!.startsWith("自己调：竖屏 70 dp · 横屏 30 dp\n"))
        // 默认 is the theme's again
        assertFalse(row.callChangeListener("2"))
        press(AlertDialog.BUTTON_NEUTRAL)
        assertEquals(listOf(0, 0, 0, true), stored())
    }

    // px under the keys by the bar: upright and turned, whatever it turns out to be
    private fun places() = listOf(false, true).map { landscape ->
        listOf(0, 24, 48).map { bar -> KeyboardArea.bottomSpace(KeyboardArea.screen(app).copy(landscape = landscape, imeNavPx = app.dp(bar))).let { (under, over) -> under + over } }
    }

    private fun sliders(row: BottomPaddingPreference): Pair<SeekBar, SeekBar> {
        assertFalse(row.callChangeListener("2"))
        return bars(dialog().window!!.decorView).let { (a, b) -> a to b }
    }

    private fun step(portrait: Int, landscape: Int) {
        prefs.set(keyboard.keyboardBottomPaddingFollowTheme, false)
        prefs.set(keyboard.keyboardBottomFlush, 0)
        prefs.set(keyboard.keyboardBottomPadding, portrait)
        prefs.set(keyboard.keyboardBottomPaddingLandscape, landscape)
    }

    @Test
    @Uat("ST-402")
    fun nothingMovedNothingMoves() {
        for (old in listOf(false, true)) {
            if (old) step(20, 12)
            val before = places()
            val row = row()
            sliders(row)
            press(AlertDialog.BUTTON_POSITIVE)
            assertEquals("2", row.value)
            assertEquals(before, places())
        }
    }

    @Test
    @Uat("ST-402")
    fun theWayUpWhoseSliderWasNotMovedStaysWhereItIs() {
        step(20, 12)
        val (_, turned) = places()
        val row = row()
        sliders(row).first.progress = 70
        press(AlertDialog.BUTTON_POSITIVE)
        val upright = List(3) { app.dp(70) }
        assertEquals(listOf(upright, turned), places())
        // asked again, the other one moved: the first keeps its distance
        sliders(row).second.progress = 5
        press(AlertDialog.BUTTON_POSITIVE)
        assertEquals(listOf(upright, List(3) { app.dp(5) }), places())
    }

    @Test
    @Uat("ST-402")
    @Config(qualifiers = "zh-rCN-w851dp-h393dp-land-440dpi")
    fun turnedTheLandscapeSliderStartsWhereTheKeysAre() {
        KeyboardArea.navReported(app, app.dp(10))
        val before = places()
        val row = row()
        assertEquals(10, sliders(row).second.progress)
        press(AlertDialog.BUTTON_POSITIVE)
        assertEquals(before, places())
    }

    @Test
    @Uat("ST-402")
    @Config(qualifiers = "zh-rCN-w700dp-h900dp-port-440dpi")
    fun onAWideScreenTheDialogSaysWhichSliderActs() {
        step(70, 30)
        prefs.set(keyboard.keyboardBottomFlush, 1)
        val row = row()
        val (upright, turned) = sliders(row)
        assertEquals(70 to 30, upright.progress to turned.progress)
        assertTrue(texts(dialog().window!!.decorView).any { "都用「横屏」" in it })
        press(AlertDialog.BUTTON_POSITIVE)
        assertEquals(listOf(70, 30, 1, false), stored())
    }

    @Test
    @Uat("ST-402")
    fun theDialogScrollsAndEachSliderSaysWhichItIsAndWhere() {
        val (upright, turned) = sliders(row())
        assertTrue(generateSequence(upright.parent) { it.parent }.any { it is NestedScrollView })
        assertEquals(listOf("竖屏", "横屏"), listOf(upright, turned).map { it.contentDescription?.toString() })
        assertEquals("48 dp", ViewCompat.getStateDescription(upright)?.toString())
        upright.progress = 70
        assertEquals("70 dp", ViewCompat.getStateDescription(upright)?.toString())
        assertFalse(texts(dialog().window!!.decorView).any { "都用「横屏」" in it })
    }

    private fun texts(v: View): List<String> = listOfNotNull((v as? TextView)?.text?.toString()) + ((v as? ViewGroup)?.children?.flatMap(::texts)?.toList().orEmpty())

    @Test
    @Uat("ST-403")
    fun anOldStepIsNamedTillAnotherIsPicked() {
        prefs.set(keyboard.keyboardBottomPaddingFollowTheme, false)
        prefs.set(keyboard.keyboardBottomPadding, 20)
        prefs.set(keyboard.keyboardBottomPaddingLandscape, 12)
        val row = row()
        assertEquals(listOf("跟随主题", "贴底", "自己调", "以前选的：多"), row.entries.map { it.toString() })
        assertTrue("${row.summary}", row.summary!!.startsWith("以前选的：多\n"))
        assertEquals("opened, not written", listOf(20, 12, 0, false), stored())
        assertTrue(row.callChangeListener("1"))
        row.value = "1"
        assertEquals(listOf(0, 0, 1, false), stored())
        assertEquals(3, row.entries.size)
    }
}
