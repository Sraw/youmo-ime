/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Outline
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.os.Build
import android.view.View
import android.widget.ImageView
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.BoardImages
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.LookXml
import org.fcitx.fcitx5.android.engine.rs.RustFloating
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.NavigationBarManager
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneFonts
import org.fcitx.fcitx5.android.input.keyboard.canvas.ScenePainter
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemes
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemesRule
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneWindow
import org.fcitx.fcitx5.android.input.keyboard.canvas.drawn
import org.fcitx.fcitx5.android.input.keyboard.canvas.keepPicture
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.look.BoardBase
import org.fcitx.fcitx5.android.scene.look.Crop
import org.fcitx.fcitx5.android.scene.look.Picture
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.roundToInt

/** Floating, one-handed and split, the window round the keys is the theme's; a theme setting none of it has the app's look of before. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = WindowThemeTest.PORTRAIT)
class WindowThemeTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val themes = SceneThemesRule()

    @After
    fun tearDown() {
        RuntimeEnvironment.setQualifiers(PORTRAIT)
    }

    private fun everything() = themes.styled(STYLES)

    private val theme get() = ThemeManager.prefs

    private fun dp(h: KeyboardHarness, v: Int) = (v * h.service.resources.displayMetrics.density).toInt()

    private fun handle(h: KeyboardHarness): FloatingHandle = KeyboardHarness.find<FloatingHandle>(h.inputView) ?: error("no handle")

    private fun card(h: KeyboardHarness): View =
        KeyboardHarness.all(h.inputView.rootView).firstOrNull { it.outlineProvider?.javaClass?.name?.contains("FloatingCorners") == true }
            ?: error("no floating card: no view with the FloatingCorners outline (renamed?)")

    private fun radius(v: View) = Outline().also { v.outlineProvider.getOutline(v, it) }.radius

    private fun sideButtons(h: KeyboardHarness): List<ImageView> = listOf(R.string.split_dock_move_left, R.string.split_dock_move_right, R.string.one_handed_exit)
        .flatMap { d -> KeyboardHarness.all(h.inputView).filter { it is ImageView && it.contentDescription == h.service.getString(d) }.toList() }
        .map { it as ImageView }

    // only with WINDOW_SHOTS=1: drawing and encoding costs every run for no one
    private fun keep(h: KeyboardHarness, name: String) = keepPicture(System.getenv("WINDOW_SHOTS") == "1", h.inputView, "build/t7a-window", name)

    private fun started(h: KeyboardHarness): KeyboardHarness = h.apply {
        start()
        after(1000)
        relayout()
    }

    private fun navigationBar(h: KeyboardHarness) {
        val insets = WindowInsetsCompat.Builder().setInsets(WindowInsetsCompat.Type.navigationBars(), Insets.of(0, 0, 0, NAV)).build()
        ViewCompat.dispatchApplyWindowInsets(h.inputView, insets)
        h.relayout()
    }

    @Suppress("DEPRECATION")
    private fun barColor(h: KeyboardHarness) = h.service.window.window!!.navigationBarColor

    private fun darkButtons(h: KeyboardHarness) = h.service.window.window!!.let {
        WindowCompat.getInsetsController(it, it.decorView).isAppearanceLightNavigationBars
    }

    @Test
    fun floatingTheFrameAndTheHandleAreTheThemes() {
        everything()
        prefs.setStyle(KeyboardStyle.FLOATING)
        KeyboardHarness().use { h ->
            started(h)
            val card = card(h)
            assertEquals(dp(h, 20).toFloat(), radius(card), 0f)
            assertEquals(dp(h, 12).toFloat(), card.elevation, 0f)
            assertEquals(GREEN, card.outlineSpotShadowColor)
            assertEquals(GREEN, card.outlineAmbientShadowColor)
            assertEquals(RED, drawn(card).getPixel(0, card.height / 2))
            val handle = handle(h)
            assertEquals(BLUE, (handle.background as ColorDrawable).color)
            val grip = (0 until handle.childCount).map(handle::getChildAt).first { it.background is GradientDrawable }
            assertEquals(dp(h, 60) to dp(h, 8), grip.layoutParams.width to grip.layoutParams.height)
            assertEquals(YELLOW, (grip.background as GradientDrawable).color!!.defaultColor)
            val dock = h.described(h.service.getString(R.string.floating_keyboard_dock)) as ImageView
            assertEquals(PorterDuffColorFilter(CYAN, PorterDuff.Mode.SRC_IN), dock.colorFilter)
            // floating, the app is under the bar, not the keyboard: no colour of the theme's there
            navigationBar(h)
            assertTrue(strips(h).isEmpty())
            keep(h, "floating")
            NavigationBarManager().evaluate(h.service.window.window!!, false)
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.VANILLA_ICE_CREAM) assertEquals(BROWN, barColor(h))
            assertFalse("light buttons on the dark brown", darkButtons(h))
        }
    }

    @Test
    fun oneHandedTheSideButtonsAndTheNavigationBarAreTheThemes() {
        everything()
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Left)
        prefs.set(theme.alwaysShowHandle, true)
        KeyboardHarness().use { h ->
            started(h)
            val shown = sideButtons(h).filter { h.shown(it) }
            assertEquals("the arrow across and the whole width again", 2, shown.size)
            for (b in shown) sideButton(h, b)
            // 全部 (the default): the keyboard drawn behind the bar, a strip of `@one-handed`'s colour in its room
            navigationBar(h)
            assertEquals(listOf(NAV), strips(h, GREY))
            assertEquals(NAVY, (handle(h).background as ColorDrawable).color)
            keep(h, "one_handed_left")
        }
    }

    // the keys' own fill over a picture goes on under the bar and their bottom padding, not the picture
    @Test
    @Uat("ST-261")
    fun overAPictureTheKeysFillGoesOnUnderTheBar() {
        themes.styled("<style select=\"keyboard\" fill=\"#202830\"/>")
        prefs.set(AppPrefs.getInstance().keyboard.keyboardBottomPaddingFollowTheme, false)
        prefs.set(AppPrefs.getInstance().keyboard.keyboardBottomPadding, 10)
        val pictured = pictured()
        KeyboardHarness(pictured).use { h ->
            started(h)
            navigationBar(h)
            assertEquals(listOf(dp(h, 10), NAV), strips(h, SLATE).sorted())
            NavigationBarManager().evaluate(h.service.window.window!!, true)
            assertFalse("light buttons on the dark fill, the theme light", darkButtons(h))
        }
        // the picture seen through the keys: it goes on under the bar itself
        themes.styled("<style select=\"keyboard\" fill=\"picture\"/>")
        KeyboardHarness(pictured).use { h ->
            started(h)
            navigationBar(h)
            assertTrue(KeyboardHarness.all(h.inputView).none { it.isShown && it.height == NAV && it.background is ColorDrawable })
        }
        // side paddings: the fill beside the keys too, down to the corners, no strip of the picture there
        themes.styled("<style select=\"keyboard\" fill=\"#202830\"/>")
        prefs.set(AppPrefs.getInstance().keyboard.keyboardSidePaddingFollowTheme, false)
        prefs.set(AppPrefs.getInstance().keyboard.keyboardSidePadding, 12)
        KeyboardHarness(pictured).use { h ->
            started(h)
            navigationBar(h)
            val sides = KeyboardHarness.all(h.inputView).filter { it.isShown && it.width == dp(h, 12) && (it.background as? ColorDrawable)?.color == SLATE }.toList()
            assertEquals(2, sides.size)
            assertTrue(sides.all { it.bottom == (it.parent as View).height })
        }
    }

    // the picture seen through the keys: what the system paints under them follows its bottom row as read, that theme's alone
    @Test
    @Uat("ST-261")
    fun overAPictureSeenThroughTheBarFollowsItsBottomRow() {
        themes.styled("<style select=\"keyboard\" fill=\"picture\"/>")
        KeyboardHarness(pictured()).use { h ->
            started(h)
            val window = h.service.window.window!!
            val bar = NavigationBarManager().apply { evaluate(window, true) }
            bar.picture(window, ThemeManager.activeTheme, WHITE)
            assertTrue("dark buttons on its white bottom row", darkButtons(h))
            bar.picture(window, ThemeManager.activeTheme, BLACK)
            assertFalse("light ones on its black one", darkButtons(h))
            bar.picture(window, TestThemes.PixelDark, WHITE)
            assertEquals("another theme's row: the theme's own colour till its is read", SceneWindow.darkButtonsOn(ThemeManager.activeTheme.backgroundColor), darkButtons(h))
        }
    }

    // a gradient's stops where the theme puts them: the keys drawn end on the colour the bar and their padding are given
    @Test
    fun theKeysAreDrawnEndingOnTheColourUnderThem() {
        themes.styled("<style select=\"keyboard\" fill=\"linear(90deg, #ff0000 0%, #00ff00 50%, #0000ff 100%)\"/>")
        KeyboardHarness().use { h ->
            started(h)
            val gradient = KeyboardHarness.boardCanvas(h.inputView)!!.scene!!.base.filterIsInstance<Op.Gradient>().first()
            val box = gradient.shape.bounds
            val b = Bitmap.createBitmap(box.right.toInt(), box.bottom.toInt(), Bitmap.Config.ARGB_8888)
            val look = TestThemes.PixelLight.look
            ScenePainter(View(h.service), look, BoardImages.NONE, SceneFonts(look)).draw(Canvas(b), listOf(gradient))
            val under = SceneWindow.keyboardBottom(ThemeManager.activeTheme, emptySet())!!
            assertEquals(0xFF00FF00.toInt(), under)
            val drawn = b.getPixel(box.centerX.toInt(), box.bottom.toInt() - 1)
            for (shift in listOf(24, 16, 8, 0)) {
                assertEquals("#%08x against #%08x".format(under, drawn), (under ushr shift and 0xFF).toDouble(), (drawn ushr shift and 0xFF).toDouble(), 4.0)
            }
        }
    }

    private fun pictured() = Theme.Custom(
        "pictured", false,
        TestThemes.PixelLight.look.copy(picture = Picture("/themes/p/src.jpg", Crop("/themes/p/p.jpg", null, 0), null, 80, 0), base = BoardBase.Picture),
    )

    @Test
    fun theBarsButtonsAreTheColourThatStandsOutMore() {
        // black on a mid grey stands out more than white, though its luminance is under a half (0.22)
        assertTrue(SceneWindow.darkButtonsOn(GREY))
        assertTrue(SceneWindow.darkButtonsOn(0xFFFFFFFF.toInt()))
        assertTrue(SceneWindow.darkButtonsOn(0x00FFFFFF))
        assertFalse(SceneWindow.darkButtonsOn(0xFF000000.toInt()))
        assertFalse(SceneWindow.darkButtonsOn(BROWN))
        assertFalse(SceneWindow.darkButtonsOn(0xFF595959.toInt()))
    }

    @Test
    fun splitTheSideButtonsAndTheGapAreTheThemes() {
        everything()
        prefs.setStyle(KeyboardStyle.SPLIT)
        RuntimeEnvironment.setQualifiers(LANDSCAPE)
        KeyboardHarness().use { h ->
            started(h)
            val t = h.key("t").bounds
            val y = h.key("y").bounds
            val at = IntArray(2).also(h.inputView::getLocationInWindow)
            val picture = drawn(h.inputView)
            assertEquals(GAP, picture.getPixel((t.right + y.left) / 2 - at[0], t.centerY() - at[1]))
            keep(h, "split_land")
            h.tap(h.key("符"))
            h.after(1000)
            h.relayout()
            val shown = sideButtons(h).filter { h.shown(it) }
            assertEquals("the arrow across", 1, shown.size)
            sideButton(h, shown.single())
            keep(h, "split_land_symbols")
        }
    }

    @Test
    fun aThemeOfNoneIsTheAppsLookOfBefore() {
        prefs.setStyle(KeyboardStyle.FLOATING)
        prefs.set(theme.floatingHandle, FloatingHandleSide.Top)
        val t = TestThemes.PixelLight
        KeyboardHarness(t).use { h ->
            started(h)
            val keys = ThemeManager.shownLook(t).keys
            assertEquals(dp(h, RustFloating.cornerDp(keys.radiusDp, keys.gap.h, keys.gap.v, keys.blocks)).toFloat(), radius(card(h)), 0f)
            assertEquals(dp(h, 6).toFloat(), card(h).elevation, 0f)
            assertEquals(null, card(h).foreground)
            val handle = handle(h)
            assertEquals(oldHandleColor(t.barColor, t.keyTextColor), (handle.background as ColorDrawable).color)
            val grip = (0 until handle.childCount).map(handle::getChildAt).first { it.background is GradientDrawable }
            assertEquals(dp(h, 36) to dp(h, 4), grip.layoutParams.width to grip.layoutParams.height)
            assertEquals(t.altKeyTextColor, (grip.background as GradientDrawable).color!!.defaultColor)
        }
        prefs.set(theme.floatingHandle, FloatingHandleSide.Bottom)
        KeyboardHarness(t).use { h ->
            started(h)
            assertEquals(null, handle(h).background)
        }
        prefs.setStyleDefault()
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Left)
        KeyboardHarness(t).use { h ->
            started(h)
            for (b in sideButtons(h).filter { h.shown(it) }) {
                assertEquals(PorterDuffColorFilter(t.altKeyTextColor, PorterDuff.Mode.SRC_IN), b.colorFilter)
                assertEquals("the borderless ripple alone", 0, (b.background as RippleDrawable).numberOfLayers)
            }
            navigationBar(h)
            assertTrue("no strip of a colour of its own", KeyboardHarness.all(h.inputView).none { it.isShown && it.height == NAV })
        }
    }

    @Test
    fun aLookThatMadeNoThemeIsTheAppsLookOfBefore() {
        SceneThemes.source = { _, _, _ -> LookXml("<theme/>", emptyMap()) }
        prefs.setStyle(KeyboardStyle.FLOATING)
        prefs.set(theme.floatingHandle, FloatingHandleSide.Top)
        val t = TestThemes.PixelLight
        KeyboardHarness(t).use { h ->
            started(h)
            val keys = ThemeManager.shownLook(t).keys
            assertEquals(dp(h, RustFloating.cornerDp(keys.radiusDp, keys.gap.h, keys.gap.v, keys.blocks)).toFloat(), radius(card(h)), 0f)
            assertEquals(dp(h, 6).toFloat(), card(h).elevation, 0f)
            assertEquals(oldHandleColor(t.barColor, t.keyTextColor), (handle(h).background as ColorDrawable).color)
        }
    }

    private fun sideButton(h: KeyboardHarness, b: ImageView) {
        assertEquals(PorterDuffColorFilter(ICON, PorterDuff.Mode.SRC_IN), b.colorFilter)
        val shape = (b.background as RippleDrawable).getDrawable(0) as GradientDrawable
        assertEquals(MAGENTA, shape.color!!.defaultColor)
        assertEquals(GradientDrawable.RECTANGLE, shape.shape)
        assertEquals(dp(h, 6).toFloat(), shape.cornerRadius, 0f)
    }

    private fun strips(h: KeyboardHarness, color: Int = BROWN): List<Int> = KeyboardHarness.all(h.inputView)
        .filter { it.isShown && it.height > 0 && (it.background as? ColorDrawable)?.color == color }.map { it.height }.toList()

    private fun oldHandleColor(base: Int, ink: Int): Int {
        fun mix(shift: Int): Int {
            val b = base ushr shift and 0xFF
            val i = ink ushr shift and 0xFF
            return (b + (i - b) * 0.1f).roundToInt() shl shift
        }
        return (base and 0xFF000000.toInt()) or mix(16) or mix(8) or mix(0)
    }

    companion object {
        const val PORTRAIT = "w393dp-h851dp-port-440dpi"
        private const val LANDSCAPE = "w851dp-h393dp-land-440dpi"

        private const val RED = 0xFFFF0000.toInt()
        private const val GREEN = 0xFF00FF00.toInt()
        private const val BLUE = 0xFF0000FF.toInt()
        private const val YELLOW = 0xFFFFFF00.toInt()
        private const val CYAN = 0xFF00FFFF.toInt()
        private const val MAGENTA = 0xFFFF00FF.toInt()
        private const val ICON = 0xFF112233.toInt()
        private const val GAP = 0xFF123456.toInt()
        private const val BROWN = 0xFF654321.toInt()
        private const val GREY = 0xFF808080.toInt()
        private const val NAVY = 0xFF000080.toInt()
        private const val SLATE = 0xFF202830.toInt()
        private const val WHITE = 0xFFFFFFFF.toInt()
        private const val BLACK = 0xFF000000.toInt()

        private const val NAV = 48

        private const val STYLES = """
  <style select="frame" radius="20dp" border="3dp #ff0000" shadow="0 0 12dp #00ff00"/>
  <style select="handle" fill="#0000ff" color="#ffff00" icon-color="#00ffff" width="60dp" height="8dp"/>
  <style select="side-button" fill="#ff00ff" icon-color="#112233" shape="rect" radius="6dp" overlay="#40000000"/>
  <style select="split-gap" fill="#123456"/>
  <style select="navbar" color="#654321"/>
  <style select="@one-handed navbar" color="#808080"/>
  <style select="@one-handed handle" fill="#000080"/>
  <style select="side-button:pressed" overlay="#50000000"/>"""
    }
}
