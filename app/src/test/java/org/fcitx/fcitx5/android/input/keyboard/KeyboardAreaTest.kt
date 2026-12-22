/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.graphics.Point
import android.os.Build
import android.provider.Settings
import androidx.core.graphics.Insets
import androidx.core.view.WindowInsetsCompat
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.scene.theme.Twin
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.Shipped
import org.fcitx.fcitx5.android.ui.main.settings.theme.KeyboardPreviewUi
import org.fcitx.fcitx5.android.utils.navbarFrameHeight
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
import org.robolectric.annotation.Config
import splitties.dimensions.dp
import org.fcitx.fcitx5.android.scene.theme.KeyboardSizes as ThemeSizes

/** A theme's size followed by default, a level picked over it, the cap ([KeyboardHeightCap]) last either way. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class KeyboardAreaTest {

    @get:Rule
    val prefs = PrefsRule()

    private val ctx get() = RuntimeEnvironment.getApplication()
    private val keyboard get() = AppPrefs.getInstance().keyboard
    private val was = KeyboardArea.themeSizes
    private val realSize = KeyboardArea.realSizeOf

    // one a test before kept is no answer of this test's qualifiers
    @Before
    fun noDisplayKept() {
        KeyboardArea.forgetDisplay()
    }

    @After
    fun theThemesOwn() {
        KeyboardArea.themeSizes = was
        KeyboardArea.realSizeOf = realSize
        KeyboardArea.forgetDisplay()
    }

    private fun theme(sizes: ThemeSizes) {
        KeyboardArea.themeSizes = { sizes }
    }

    @Test
    fun gestureNavigationIsReadOffTheBottomBarsInsetsBeforeTheSetting() {
        // the emulator's IME window (API 36): gestures 66 under a 132 tappable frame, three buttons 132 and 132
        assertEquals(true, KeyboardArea.gestureBar(66, 132))
        assertEquals(false, KeyboardArea.gestureBar(132, 132))
        // a ROM drawing no switcher frame: nothing tappable over the gesture strip
        assertEquals(true, KeyboardArea.gestureBar(48, 0))
        assertEquals(null, KeyboardArea.gestureBar(0, 0))
        Settings.Secure.putInt(ctx.contentResolver, "navigation_mode", 0)
        val gestures = WindowInsetsCompat.Builder()
            .setInsets(WindowInsetsCompat.Type.navigationBars(), Insets.of(0, 0, 0, 66))
            .setInsets(WindowInsetsCompat.Type.tappableElement(), Insets.of(0, 0, 0, 132))
            .build()
        assertTrue("the insets outrank a setting left unwritten", KeyboardArea.gestureNavigation(ctx, gestures))
        assertFalse(KeyboardArea.gestureNavigation(ctx))
        Settings.Secure.putInt(ctx.contentResolver, "navigation_mode", 2)
        assertTrue("no bar at the bottom: the setting", KeyboardArea.gestureNavigation(ctx, WindowInsetsCompat.Builder().build()))
    }

    @Test
    fun theBuiltInThemeSetsNoneTodaysLook() {
        assertEquals(ThemeSizes(), was())
        val screen = ctx.resources.displayMetrics.heightPixels
        assertEquals(screen * 30 / 100, KeyboardArea.requestedHeight(ctx))
        assertEquals(0, KeyboardArea.sidePadding(ctx))
        assertEquals(0, overTheBar())
        assertFalse(keyboardCompact())
    }

    @Test
    fun theThemeSetsAHeight() {
        theme(ThemeSizes(height = Twin(40.0, 55.0), sidePadding = Twin(12.0, 40.0), bottomPadding = Twin(6.0, 2.0)))
        val screen = ctx.resources.displayMetrics.heightPixels
        assertEquals((screen * 0.40).toInt(), KeyboardArea.requestedHeight(ctx))
        assertEquals(ctx.dp(12), KeyboardArea.sidePadding(ctx))
        assertEquals(ctx.dp(6), overTheBar())
        assertEquals(ctx.resources.displayMetrics.widthPixels - 2 * ctx.dp(12), KeyboardArea.keysWidth(ctx))
        assertEquals(KeyboardArea.requestedHeight(ctx), KeyboardArea.keysHeight(ctx, 0))
        prefs.set(keyboard.keyboardHeightFollowTheme, false)
        prefs.set(keyboard.keyboardHeightPercent, 20)
        prefs.set(keyboard.keyboardHeightPercentLandscape, 34)
        assertEquals(screen * 20 / 100, KeyboardArea.requestedHeight(ctx))
        assertTrue(keyboardCompact())
        assertEquals(ctx.dp(12), KeyboardArea.sidePadding(ctx))
    }

    @Test
    fun theKeyboardsWidthIsLessTheSidePaddingFollowed() {
        assertEquals(393, TextKeyboard.widthDp(ctx))
        // a fraction of a dp cut as KeyboardArea.sidePadding's: 393 - 9.5
        theme(ThemeSizes(sidePadding = Twin(4.75, 30.0)))
        assertEquals(383, TextKeyboard.widthDp(ctx))
        prefs.set(keyboard.keyboardSidePaddingFollowTheme, false)
        prefs.set(keyboard.keyboardSidePadding, 8)
        assertEquals(377, TextKeyboard.widthDp(ctx))
    }

    @Test
    fun aThemesHeightPastTheCapIsCut() {
        theme(ThemeSizes(height = Twin(90.0, 90.0), bottomPadding = Twin(10.0, 10.0)))
        val screen = ctx.resources.displayMetrics.heightPixels
        val bars = ctx.dp(KawaiiBarComponent.heightDp())
        // 90% asked: the app keeps 120 dp of the room predicted
        val room = KeyboardArea.predictedRoom(KeyboardArea.screen(ctx))
        val keys = KeyboardArea.keysHeight(ctx, 0)
        assertEquals(ctx.dp(Shipped.MIN_APP_DP), room - bars - ctx.dp(10) - keys)
        assertTrue(keys < KeyboardArea.requestedHeight(ctx))
        assertTrue(room < screen)
    }

    @Test
    fun theRoomPredictedLeavesTheStatusBarAndTheInputMethodsBarOut() {
        val s = KeyboardArea.screen(ctx)
        assertEquals(s.realHeightPx - s.statusBarPx - s.imeNavPx, KeyboardArea.predictedRoom(s))
        assertTrue(s.statusBarPx > 0)
        assertEquals(SHORT_SIDE_DP, s.shortSideDp)
        assertFalse(s.large)
        // 贴底 under 全部: nothing kept for the bar; below API 35 a background of 无 fits the window above it all the same
        prefs.set(keyboard.keyboardBottomFlush, 1)
        assertEquals(s.realHeightPx - s.statusBarPx, KeyboardArea.predictedRoom(s))
    }

    @Test
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun aDisplayNotYetTurnedIsNotKeptForTheTurn() {
        // just turned, the window manager may still say the size upright: asked again
        var asked = 0
        var upright = true
        KeyboardArea.realSizeOf = { asked++; if (upright) Point(1080, 2340) else Point(2340, 1080) }
        assertEquals(SHORT_SIDE_DP, KeyboardArea.screen(ctx).shortSideDp)
        KeyboardArea.screen(ctx)
        assertEquals(2, asked)
        upright = false
        KeyboardArea.screen(ctx)
        KeyboardArea.screen(ctx)
        assertEquals("as turned now: kept", 3, asked)
    }

    @Test
    @Uat("LS-49")
    @Config(qualifiers = "w601dp-h962dp-port-mdpi")
    fun aTabletAShortSideOver600IsLargeWhicheverWayHeld() {
        // its bar may leave the window under 600 across: the display's short side says large
        val s = KeyboardArea.screen(ctx)
        assertEquals(601, s.shortSideDp)
        assertTrue(s.large)
        val (up, turned) = KeyboardArea.screens(ctx)
        assertTrue(up.large && turned.large)
    }

    @Test
    @Uat("PR-61")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun aPhoneTurnedAsksForFourRowsOf48() {
        // 标准 turned: 4 × 48 dp, not 49% of the height
        assertEquals(ctx.dp(4 * 48), KeyboardArea.requestedHeight(ctx))
        val s = KeyboardArea.screen(ctx)
        assertEquals(s.heightPx * 49 / 100, KeyboardArea.floatingBase(ctx))
    }

    @Test
    fun aThemesBottomPaddingFollowedIsNoFlush() {
        fun space() = KeyboardArea.bottomSpace(KeyboardArea.screen(ctx).copy(imeNavPx = ctx.dp(48)))
        prefs.set(keyboard.keyboardBottomFlush, 1)
        assertEquals(0 to 0, space())
        theme(ThemeSizes(bottomPadding = Twin(4.0, 4.0)))
        assertEquals(ctx.dp(48) to ctx.dp(4), space())
        prefs.set(keyboard.keyboardBottomPaddingFollowTheme, false)
        assertEquals(0 to 0, space())
    }

    private fun overTheBar() = KeyboardArea.bottomSpace(KeyboardArea.screen(ctx)).second

    @Test
    @Uat("ST-402")
    fun theSlidersStartWhereTheKeysAre() {
        KeyboardArea.navReported(ctx, ctx.dp(24))
        assertEquals(24, KeyboardArea.fromEdge(ctx, null).first)
        prefs.set(keyboard.keyboardBottomPaddingFollowTheme, false)
        prefs.set(keyboard.keyboardBottomPadding, 20)
        assertEquals("an old 多", 44, KeyboardArea.fromEdge(ctx, null).first)
        prefs.set(keyboard.keyboardBottomFlush, 1)
        prefs.set(keyboard.keyboardBottomPaddingLandscape, 12)
        assertEquals(20 to 12, KeyboardArea.fromEdge(ctx, null))
    }

    // unfolded, a tablet: 600 dp wide upright too, the keyboard on the landscape number either way up
    @Test
    @Uat("ST-402")
    @Config(qualifiers = "w700dp-h900dp-port-440dpi")
    fun onAWideScreenEachSliderStartsAtItsOwnNumber() {
        prefs.set(keyboard.keyboardBottomPaddingFollowTheme, false)
        prefs.set(keyboard.keyboardBottomFlush, 1)
        prefs.set(keyboard.keyboardBottomPadding, 70)
        prefs.set(keyboard.keyboardBottomPaddingLandscape, 30)
        assertEquals(70 to 30, KeyboardArea.fromEdge(ctx, null))
        prefs.set(keyboard.keyboardBottomFlush, 0)
        prefs.set(keyboard.keyboardBottomPadding, 20)
        prefs.set(keyboard.keyboardBottomPaddingLandscape, 12)
        KeyboardArea.navReported(ctx, ctx.dp(24))
        assertEquals("the landscape one over the bar under the keyboard now", 36, KeyboardArea.fromEdge(ctx, null).second)
    }

    @Test
    @Uat("ST-402")
    fun theSliderOfTheOtherWayUpStartsOverTheBarSeenThere() {
        KeyboardArea.navReported(ctx, ctx.dp(48))
        KeyboardArea.realSizeOf = { realSize(it).let { p -> Point(maxOf(p.x, p.y), minOf(p.x, p.y)) } }
        KeyboardArea.navReported(ctx, ctx.dp(10))
        KeyboardArea.realSizeOf = realSize
        assertEquals(48 to 10, KeyboardArea.fromEdge(ctx, null))
    }

    // LineageOS: gestures, their inset alone told
    @Test
    @Uat("ST-39")
    fun aPageToldOfNoBarButTheGesturesHasTheirsUnderTheKeys() {
        val page = WindowInsetsCompat.Builder().setInsets(WindowInsetsCompat.Type.systemGestures(), Insets.of(0, 0, 0, ctx.dp(30))).build()
        assertEquals(maxOf(ctx.dp(30), ctx.navbarFrameHeight()), KeyboardArea.navUnder(ctx, page))
    }

    @Test
    @Uat("ST-402")
    fun aDraggedSliderShowsInThePreviewAndIsNotKept() {
        KeyboardArea.navReported(ctx, ctx.dp(48))
        val ui = KeyboardPreviewUi(ctx, ThemeManager.activeTheme).also { it.recalculateSize() }
        val stored = ui.intrinsicHeight
        ui.tryBottom(80 to 0)
        assertEquals(ctx.dp(80) - ctx.dp(48), ui.intrinsicHeight - stored)
        ui.tryBottom(10 to 0)
        assertEquals("lower than the bar", ctx.dp(10) - ctx.dp(48), ui.intrinsicHeight - stored)
        ui.tryBottom(null)
        assertEquals(stored, ui.intrinsicHeight)
    }

    @Test
    @Uat("ST-39")
    fun thePreviewLeavesTheRoomTheKeyboardsOwnWindowWasTold() {
        fun height() = KeyboardPreviewUi(ctx, ThemeManager.activeTheme).also { it.recalculateSize() }.intrinsicHeight
        KeyboardArea.navReported(ctx, 0)
        val none = height()
        KeyboardArea.navReported(ctx, ctx.dp(24))
        assertEquals(ctx.dp(24), height() - none)
        prefs.set(keyboard.keyboardBottomPaddingFollowTheme, false)
        prefs.set(keyboard.keyboardBottomFlush, 1)
        assertEquals("贴底", none, height())
    }

    @Test
    fun aBarReportedBeforeTheNavigationChangedIsNoGuide() {
        Settings.Secure.putInt(ctx.contentResolver, "navigation_mode", 2)
        KeyboardArea.navReported(ctx, ctx.dp(24))
        fun page(bars: Int) = WindowInsetsCompat.Builder().setInsets(WindowInsetsCompat.Type.navigationBars(), Insets.of(0, 0, 0, bars)).build()
        assertEquals(ctx.dp(24), KeyboardArea.navUnder(ctx, page(0)))
        Settings.Secure.putInt(ctx.contentResolver, "navigation_mode", 0)
        assertEquals("the page has none either", 0, KeyboardArea.navUnder(ctx, page(0)))
        assertEquals(maxOf(ctx.dp(40), ctx.navbarFrameHeight()), KeyboardArea.navUnder(ctx, page(ctx.dp(40))))
    }

    private companion object {
        // the configuration rounds its dp from API 30 (393), cuts them below (392), as KeyboardArea does
        val SHORT_SIDE_DP = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) 393 else 392
    }
}
