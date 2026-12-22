/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.Shipped
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import kotlin.math.roundToInt

/** The keys worked out in the window's room less what the view keeps for the navigation bar, once laid out and again as the bar's insets come. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w851dp-h393dp-land-440dpi")
class ImeRoomViewTest {

    @get:Rule
    val prefs = PrefsRule()

    private fun dp(v: Int) = (v * RuntimeEnvironment.getApplication().resources.displayMetrics.density).roundToInt()

    private class Shown(val app: Int, val keys: Int)

    // laid out twice: the keys worked out after it
    private fun KeyboardHarness.shownUnder(nav: Int): Shown {
        val insets = WindowInsetsCompat.Builder().setInsets(WindowInsetsCompat.Type.navigationBars(), Insets.of(0, 0, 0, nav)).build()
        ViewCompat.dispatchApplyWindowInsets(inputView, insets)
        relayout()
        relayout()
        return Shown(box(keyboard).top - box(inputView).top, box(board).height())
    }

    private fun under(keyboards: ImKeyboards.Chosen? = null): Shown {
        prefs.set(AppPrefs.getInstance().keyboard.keyboardHeightPercentLandscape, 60)
        prefs.set(AppPrefs.getInstance().internal.zhuyinTraditionalTold, true)
        return KeyboardHarness(keyboards = keyboards).use { h ->
            h.start()
            h.relayout()
            h.relayout()
            h.shownUnder(dp(48))
        }
    }

    @Test
    @Uat("LS-47", "LS-48")
    fun theAppKeeps120dpUnderTheBar() {
        val shown = under()
        assertTrue("app ${shown.app} px", shown.app >= dp(Shipped.MIN_APP_DP) - 2)
        assertTrue("keys ${shown.keys} px", shown.keys >= dp(4 * KeyboardHeightCap.MIN_ROW_DP) - 2)
    }

    @Test
    @Uat("LS-55")
    @Config(qualifiers = "w851dp-h340dp-land-440dpi")
    fun aNewViewsFirstFrameIsItsLast() {
        // the window here has no status bar, the guess (ImeRoom) leaves one out, as under a full-screen app: keys grown a
        // frame after the window showed covered a field placed by the keyboard's first height (Bilibili's 弹幕 bar)
        val s = KeyboardArea.screen(RuntimeEnvironment.getApplication())
        assertTrue("the guess is short of the window", KeyboardArea.predictedRoom(s) < s.realHeightPx)
        prefs.set(AppPrefs.getInstance().keyboard.keyboardHeightPercentLandscape, 60)
        KeyboardHarness().use { h ->
            h.start()
            val settled = h.box(h.board).height()
            // made anew, as the first show makes it, and laid out by the window
            prefs.set(AppPrefs.getInstance().advanced.disableAnimation, true)
            val heights = mutableListOf<Int>()
            h.board.addOnLayoutChangeListener { v, _, _, _, _, _, _, _, _ -> heights += v.height }
            h.idle()
            h.idle()
            assertEquals(listOf(settled), heights.distinct())
        }
    }

    @Test
    @Uat("LS-47")
    fun theBarsInsetsComingWorkTheKeysOutAgain() {
        // laid out before the bar is told (0), then told (48 dp): the keys give the bar its room, the app keeps 120 dp
        prefs.set(AppPrefs.getInstance().keyboard.keyboardHeightPercentLandscape, 60)
        KeyboardHarness().use { h ->
            h.start()
            val none = h.shownUnder(0)
            val bar = h.shownUnder(dp(48))
            assertEquals(dp(Shipped.MIN_APP_DP).toFloat(), none.app.toFloat(), 2f)
            assertEquals(dp(Shipped.MIN_APP_DP).toFloat(), bar.app.toFloat(), 2f)
            assertEquals(dp(48).toFloat(), (none.keys - bar.keys).toFloat(), 2f)
            val again = h.shownUnder(dp(48) + 1)
            assertEquals(bar.keys, again.keys)
        }
    }

    private fun KeyboardHarness.underKeys(nav: Int): Int {
        shownUnder(nav)
        return box(inputView).bottom - box(board).bottom
    }

    // the bar changes with the keyboard up, as the system's navigation mode does
    private fun distances(style: KeyboardStyle, padding: Int, flush: Boolean): List<Int> {
        val keyboard = AppPrefs.getInstance().keyboard
        prefs.set(keyboard.keyboardBottomPaddingFollowTheme, false)
        prefs.set(keyboard.keyboardBottomPadding, padding)
        prefs.set(keyboard.keyboardBottomFlush, if (flush) 1 else 0)
        KeyboardStyles.set(RuntimeEnvironment.getApplication(), landscape = false, style)
        return KeyboardHarness().use { h ->
            h.start()
            listOf(48, 24, 0, 48).map { h.underKeys(dp(it)) }
        }
    }

    @Test
    @Uat("ST-402")
    @Config(qualifiers = "w393dp-h851dp-port-440dpi")
    fun fromTheEdgeTheKeysStayWhereTheyAreWhateverTheBar() {
        for (style in listOf(KeyboardStyle.NORMAL, KeyboardStyle.ONE_HANDED)) {
            assertEquals("$style", listOf(dp(56), dp(56), dp(56), dp(56)), distances(style, 56, flush = true))
            assertEquals("$style: lower than the buttons", listOf(dp(12), dp(12), dp(12), dp(12)), distances(style, 12, flush = true))
        }
    }

    @Test
    @Uat("ST-403")
    @Config(qualifiers = "w393dp-h851dp-port-440dpi")
    fun whatOlderVersionsStoredStaysWhereItWas() {
        fun over(padding: Int) = listOf(48, 24, 0, 48).map { dp(it) + (padding * RuntimeEnvironment.getApplication().resources.displayMetrics.density).toInt() }
        for (step in listOf(0, 8, 20)) assertEquals("$step", over(step), distances(KeyboardStyle.NORMAL, step, flush = false))
        assertEquals("贴底", listOf(0, 0, 0, 0), distances(KeyboardStyle.NORMAL, 0, flush = true))
    }

    @Test
    @Uat("ST-39")
    fun theKeyboardTellsTheSettingsPageOfTheBarUnderIt() {
        KeyboardHarness().use { h ->
            h.start()
            for (nav in listOf(dp(24), 0, dp(48))) {
                h.shownUnder(nav)
                assertEquals(nav, KeyboardArea.navUnder(RuntimeEnvironment.getApplication(), null))
            }
        }
    }

    @Test
    @Uat("LS-50")
    @Config(qualifiers = "w780dp-h380dp-land-440dpi")
    fun aSmallPhonesZhuyinKeepsItsFiveRows() {
        // 332 dp of room: the letters' four rows leave the app 120 dp, 注音's five keep 36 dp each and take from it
        val pinyin = under()
        val zhuyin = under(ImKeyboards.Chosen(pinyin = ImKeyboard.ZHUYIN_FULL))
        assertEquals(dp(Shipped.MIN_APP_DP).toFloat(), pinyin.app.toFloat(), 2f)
        assertTrue("${pinyin.keys} px", pinyin.keys > dp(4 * KeyboardHeightCap.MIN_ROW_DP))
        assertEquals(dp(5 * KeyboardHeightCap.MIN_ROW_DP).toFloat(), zhuyin.keys.toFloat(), 2f)
        assertTrue("${zhuyin.app} px", zhuyin.app < pinyin.app)
    }
}
