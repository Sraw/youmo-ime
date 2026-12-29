/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.graphics.Point
import android.os.Build
import android.provider.Settings
import android.view.ContextThemeWrapper
import android.view.WindowInsets
import androidx.annotation.RequiresApi
import androidx.annotation.VisibleForTesting
import androidx.core.view.WindowInsetsCompat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustFloating
import org.fcitx.fcitx5.android.engine.rs.RustKeyboardSizes
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.floating.FloatingHandle
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard
import org.fcitx.fcitx5.android.input.floating.FloatingPlacer
import org.fcitx.fcitx5.android.input.floating.FloatingStore
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemes
import org.fcitx.fcitx5.android.scene.rules.ScreenShape
import org.fcitx.fcitx5.android.scene.theme.KeyboardSizes as ThemeSizes
import org.fcitx.fcitx5.android.utils.navbarFrameHeight
import org.fcitx.fcitx5.android.utils.windowManager
import kotlin.math.abs

object KeyboardArea {

    @VisibleForTesting
    internal var themeSizes: () -> ThemeSizes = {
        val theme = ThemeManager.activeTheme
        SceneThemes.of(theme, ThemeManager.shownLook(theme))?.keyboardSizes ?: ThemeSizes()
    }

    /** [bottomTried]: 自己调's sliders before they are kept, dp upright and turned. */
    fun sizes(bottomTried: Pair<Int, Int>? = null): RustKeyboardSizes {
        // first: the theme manager's preferences moved the sizes to following (ThemePrefs.migrateSizeFollow)
        val theme = themeSizes()
        val keyboard = AppPrefs.getInstance().keyboard
        fun setting(follow: ManagedPreference.PBool, portrait: ManagedPreference.PInt, landscape: ManagedPreference.PInt) =
            KeyboardSizes.Setting(follow.getValue(), portrait.getValue(), landscape.getValue())
        val sizes = KeyboardSizes(
            setting(keyboard.keyboardHeightFollowTheme, keyboard.keyboardHeightPercent, keyboard.keyboardHeightPercentLandscape),
            setting(keyboard.keyboardSidePaddingFollowTheme, keyboard.keyboardSidePadding, keyboard.keyboardSidePaddingLandscape),
            bottomTried?.let { (portrait, landscape) -> KeyboardSizes.Setting(false, portrait, landscape) }
                ?: setting(keyboard.keyboardBottomPaddingFollowTheme, keyboard.keyboardBottomPadding, keyboard.keyboardBottomPaddingLandscape),
            bottomTried != null || keyboard.bottomFlush,
            theme,
            if (bottomTried != null) -1 to -1 else keyboard.keyboardBottomOver.getValue() to keyboard.keyboardBottomOverLandscape.getValue(),
        )
        return RustKeyboardSizes(sizes)
    }

    /** The keyboard preference [key] is one [sizes] reads. */
    fun sizedBy(key: String): Boolean = AppPrefs.getInstance().keyboard.run {
        listOf(
            keyboardHeightFollowTheme, keyboardHeightPercent, keyboardHeightPercentLandscape,
            keyboardSidePaddingFollowTheme, keyboardSidePadding, keyboardSidePaddingLandscape,
            keyboardBottomPaddingFollowTheme, keyboardBottomPadding, keyboardBottomPaddingLandscape,
            keyboardBottomFlush, keyboardBottomOver, keyboardBottomOverLandscape,
        )
    }.any { it.key == key }

    /**
     * [realHeightPx] is the whole height; never [heightPx], which below API 35 already left out the navigation
     * bar. [shortSideDp] includes the bars: a 601 dp tablet whose bar left 553 is no phone.
     */
    data class Screen(
        val widthPx: Int,
        val heightPx: Int,
        val widthDp: Int,
        val density: Float,
        val landscape: Boolean,
        val realHeightPx: Int,
        val shortSideDp: Int = 0,
        val statusBarPx: Int = 0,
        val imeNavPx: Int = 0,
    ) {
        fun dp(value: Double): Int = (value.toFloat() * density).toInt()

        // Android has every cap: large by the short side alone, through the rule the other platforms call
        val large: Boolean
            get() = ScreenShape.screenClass(shortSideDp, shortSideDp, ScreenShape.Caps.ALL) == ScreenShape.ScreenClass.LARGE
    }

    fun screen(ctx: Context): Screen {
        val m = ctx.resources.displayMetrics
        val config = ctx.resources.configuration
        val d = display(ctx)
        return Screen(
            m.widthPixels, m.heightPixels, config.screenWidthDp, m.density, landscape(ctx), d.height,
            toDp(minOf(d.width, d.height), m.density, CONFIG_ROUNDS_DP), d.statusBar(d.width > d.height), d.imeNav(d.width > d.height),
        )
    }

    /** Asked of the window manager once per configuration ([displayKept]), not each measure pass (a binder call). */
    private class Display(val width: Int, val height: Int, val statusBar: (landscape: Boolean) -> Int, val imeNav: (landscape: Boolean) -> Int)

    private var displayKept: Pair<Configuration, Display>? = null

    private fun display(ctx: Context): Display {
        val now = ctx.resources.configuration
        displayKept?.takeIf { it.first == now }?.let { return it.second }
        val key = Configuration(now)
        val real = realSizeOf(ctx)
        val density = ctx.resources.displayMetrics.density
        val d = Display(real.x, real.y, statusBar(ctx), imeNav(ctx, minOf(real.x, real.y), density))
        // just turned, the window manager can still give the pre-turn size: kept only when it matches the
        // configuration's orientation
        if ((real.x > real.y) == (key.orientation == Configuration.ORIENTATION_LANDSCAPE)) displayKept = key to d
        return d
    }

    @VisibleForTesting
    internal var realSizeOf: (Context) -> Point = ::realSize

    @VisibleForTesting
    internal fun forgetDisplay() {
        displayKept = null
        navSeen.clear()
    }

    // from API 30 the window manager's where taller (a notch upright), so a prediction errs to the app's side
    private fun statusBar(ctx: Context): (Boolean) -> Int {
        val res = Resources.getSystem()
        val dimen = res.getIdentifier("status_bar_height", "dimen", "android").takeIf { it != 0 }?.let(res::getDimensionPixelSize) ?: 0
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return { dimen }
        val m = ctx.windowManager.maximumWindowMetrics
        val measured = m.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.statusBars()).top
        val nowLandscape = m.bounds.width() > m.bounds.height()
        return { landscape -> if (landscape == nowLandscape) maxOf(dimen, measured) else dimen }
    }

    /**
     * Gestures: the frame's height (48 dp: the IME window gets the bar's own window with its switcher and
     * hide buttons, not the 24 dp strip apps are told of; measured on API 34). Three buttons: theirs at
     * the bottom, none at a side. From API 30 never less than measured ([navBelow]); a measured bar
     * outranks config_showNavigationBar, which emulators leave false.
     */
    private fun imeNav(ctx: Context, shortSidePx: Int, density: Float): (Boolean) -> Int {
        val res = Resources.getSystem()
        val shown = res.getIdentifier("config_showNavigationBar", "bool", "android").takeIf { it != 0 }?.let(res::getBoolean) != false
        val gestures = gestureNavigation(ctx)
        val buttons = { landscape: Boolean -> NavBar.of(landscape, shortSidePx, density).bottom }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return guessOf(shown, gestures, 0, ctx::navbarFrameHeight, buttons)
        val m = ctx.windowManager.maximumWindowMetrics
        val bottom = m.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.navigationBars()).bottom
        val guess = guessOf(shown, gestures, bottom, ctx::navbarFrameHeight, buttons)
        return navBelow(guess, m.bounds.width() > m.bounds.height(), bottom)
    }

    /**
     * By the resources, but with gestures a bar the window manager [measured] is there whatever config_showNavigationBar
     * says (the emulator's): the IME's is then the frame, not apps' thinner strip, which made a first frame too tall.
     */
    @VisibleForTesting
    internal fun guessOf(shown: Boolean, gestures: Boolean, measured: Int, frame: () -> Int, buttons: (Boolean) -> Int): (Boolean) -> Int = when {
        gestures && (shown || measured > 0) -> frame().let { f -> { _ -> f } }
        !shown -> { _ -> 0 }
        else -> buttons
    }

    /**
     * The bar under the keyboard held [nowLandscape]: the measured [bottom] where the resources' [guess] is less.
     * The emulator's bar is there with config_showNavigationBar false, and a display landscape at rest keeps it
     * at the bottom turned; a first frame too tall for the room then left a WebView no height, and it dropped
     * its focus with the keyboard still up.
     */
    @VisibleForTesting
    internal fun navBelow(guess: (Boolean) -> Int, nowLandscape: Boolean, bottom: Int): (Boolean) -> Int =
        { landscape -> if (landscape == nowLandscape) maxOf(guess(landscape), bottom) else guess(landscape) }

    /** What says the bar under the keyboard may be another now: the navigation mode, its frame, and the bar apps are told of. */
    private data class NavKind(val mode: Int, val frame: Int, val apps: Int)

    // by the display turned or not; the inset the system last gave the keyboard's own window
    private val navSeen = HashMap<Boolean, Pair<NavKind, Int>>()

    // the application's context: the window manager may tell an input method's of another bar than an activity's
    private fun navKind(ctx: Context): NavKind {
        val app = ctx.applicationContext
        val apps = if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) 0 else
            app.windowManager.maximumWindowMetrics.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.navigationBars()).bottom
        return NavKind(Settings.Secure.getInt(app.contentResolver, NAVIGATION_MODE, 0), app.navbarFrameHeight(), apps)
    }

    private fun turned(ctx: Context) = realSizeOf(ctx.applicationContext).let { it.x > it.y }

    /** The keyboard's window was told of a bar [px] tall under it. */
    fun navReported(ctx: Context, px: Int) {
        navSeen[turned(ctx)] = navKind(ctx) to px
    }

    /**
     * For a settings page: the bar under the keyboard as the system last [navReported] it. Not told since the navigation
     * changed: guessed from the page's own [insets], which may be of a thinner strip than the keyboard's.
     */
    fun navUnder(ctx: Context, insets: WindowInsetsCompat?): Int {
        navSeen[turned(ctx)]?.takeIf { it.first == navKind(ctx) }?.let { return it.second }
        if (insets == null) return displayScreen(ctx).imeNavPx
        val told = navBarBottom(ctx, insets)
        return if (told > 0) maxOf(told, ctx.navbarFrameHeight()) else 0
    }

    /** The bar last [navReported] with the display [turned] or not, the other way than it is held now: what apps are told of may differ. */
    private fun navLast(ctx: Context, turned: Boolean): Int? =
        navSeen[turned]?.takeIf { it.first.mode == navKind(ctx).mode }?.second

    /** The navigation bar's height at the bottom by [insets]. */
    fun navBarBottom(ctx: Context, insets: WindowInsetsCompat): Int {
        fun bottom(type: Int) = insets.getInsets(type).bottom
        // in case navigation bar insets goes wrong (eg. on LineageOS 21+ with gesture navigation), or the gesture line hidden
        // still takes its room: use mandatory system gesture insets
        val told = maxOf(bottom(WindowInsetsCompat.Type.navigationBars()), bottom(WindowInsetsCompat.Type.mandatorySystemGestures()))
        val gestures = bottom(WindowInsetsCompat.Type.systemGestures())
        return if (told <= 0 && gestures > 0) maxOf(gestures, ctx.navbarFrameHeight()) else told
    }

    fun landscape(ctx: Context): Boolean = ctx.resources.configuration.let {
        ScreenShape.landscape(it.orientation == Configuration.ORIENTATION_LANDSCAPE, it.screenWidthDp)
    }

    /**
     * As InputView would see it: from API 35 the whole display; below, less the navigation bar and, from API 30,
     * upright, the cutout (turned, the window covers it); turned, the cutout's side too unless the keys go under it
     * ([underCutout]). Not [ctx]'s window: a settings page in split screen shows the keyboard full width.
     */
    fun screens(ctx: Context): Pair<Screen, Screen> = held(ctx).first

    fun displayScreen(ctx: Context): Screen = held(ctx).let { (both, turned) -> if (turned) both.second else both.first }

    /**
     * A settings page draws the keyboard in it. Only orientation, screenWidthDp/screenHeightDp and density
     * are the display's: displayMetrics may still be [ctx]'s window's, so nothing made in it reads those.
     */
    fun displayContext(ctx: Context): Context {
        val s = displayScreen(ctx)
        val config = Configuration(ctx.resources.configuration).apply {
            orientation = if (s.widthPx > s.heightPx) Configuration.ORIENTATION_LANDSCAPE else Configuration.ORIENTATION_PORTRAIT
            screenWidthDp = s.widthDp
            screenHeightDp = (s.heightPx / s.density).toInt()
        }
        return ContextThemeWrapper(ctx, ctx.theme).apply { applyOverrideConfiguration(config) }
    }

    private fun held(ctx: Context): Pair<Pair<Screen, Screen>, Boolean> {
        val density = ctx.resources.displayMetrics.density
        // the process's configuration, the display's: not an activity's own window's (split screen)
        val nowWidthDp = ctx.applicationContext.resources.configuration.screenWidthDp
        // the check as is, not through a local: lint's NewApi reads no other (a release build's lintVital failed)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) return measured(ctx, density, nowWidthDp)
        @Suppress("DEPRECATION")
        val real = Point().also { ctx.windowManager.defaultDisplay.getRealSize(it) }
        val res = Resources.getSystem()
        val shown = res.getIdentifier("config_showNavigationBar", "bool", "android").takeIf { it != 0 }?.let(res::getBoolean) != false
        val nowLandscape = real.x > real.y
        // Q's navigation_mode 2: the strip is at the bottom either way, never a side bar
        val gestures = gestureNavigation(ctx)
        fun bar(landscape: Boolean) = if (shown) NavBar.of(landscape && !gestures, minOf(real.x, real.y), density) else NavBar.NONE
        val bars = display(ctx)
        return screensOf(
            real.x, real.y, density, bar(nowLandscape), bar(!nowLandscape), 0, roundDp = false, nowWidthDp, bars.statusBar, bars.imeNav,
        ) to nowLandscape
    }

    @RequiresApi(Build.VERSION_CODES.R)
    private fun measured(ctx: Context, density: Float, nowWidthDp: Int): Pair<Pair<Screen, Screen>, Boolean> {
        val m = ctx.windowManager.maximumWindowMetrics
        val w = m.bounds.width()
        val h = m.bounds.height()
        val bars = display(ctx)
        val c = m.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.displayCutout())
        val nowLandscape = w > h
        // upright, a top cutout is on a side once turned
        val beside = if (underCutout()) 0 else if (nowLandscape) c.left + c.right else c.top + c.bottom
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) {
            return screensOf(
                w, h, density, NavBar.NONE, NavBar.NONE, 0, roundDp = true, nowWidthDp, bars.statusBar, bars.imeNav, beside,
            ) to nowLandscape
        }
        val n = m.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.navigationBars())
        val now = NavBar(n.bottom, n.left + n.right)
        val mode = Settings.Secure.getInt(ctx.contentResolver, NAVIGATION_MODE, 0)
        val other = otherBar(now, nowLandscape, density, mode) { NavBar.of(!nowLandscape, minOf(w, h), density) }
        val cutout = if (nowLandscape) c.left + c.right else c.top + c.bottom
        return screensOf(w, h, density, now, other, cutout, roundDp = true, nowWidthDp, bars.statusBar, bars.imeNav, beside) to nowLandscape
    }

    /** [roundDp]: dp rounded from API 30, truncated on 29. */
    @VisibleForTesting
    internal fun screensOf(
        width: Int,
        height: Int,
        density: Float,
        now: NavBar,
        other: NavBar,
        cutout: Int,
        roundDp: Boolean,
        nowWidthDp: Int? = null,
        statusBar: (landscape: Boolean) -> Int = { 0 },
        imeNav: (landscape: Boolean) -> Int = { 0 },
        beside: Int = 0,
    ): Pair<Screen, Screen> {
        val nowLandscape = width > height
        val shortSide = minOf(width, height)
        val longSide = maxOf(width, height)
        fun screen(landscape: Boolean): Screen {
            val w = if (landscape) longSide else shortSide
            val h = if (landscape) shortSide else longSide
            val bar = if (landscape == nowLandscape) now else other
            // turned: the cutout's strip, which the keys keep clear of ([underCutout] off)
            val widthPx = w - bar.side - (if (landscape) beside else 0)
            val worked = toDp(widthPx, density, roundDp)
            val widthDp = nowWidthDp?.takeIf { landscape == nowLandscape && abs(it - worked) <= 1 } ?: worked
            val shape = ScreenShape.landscape(landscape, widthDp)
            return Screen(
                widthPx, h - bar.bottom - (if (landscape) 0 else cutout), widthDp, density, shape, h,
                toDp(shortSide, density, roundDp), statusBar(landscape), imeNav(landscape),
            )
        }
        return screen(false) to screen(true)
    }

    private fun toDp(px: Int, density: Float, round: Boolean): Int = if (round) (px / density + HALF).toInt() else (px / density).toInt()

    private val CONFIG_ROUNDS_DP = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R

    private const val HALF = 0.5f

    /**
     * A bar at the bottom both ways up keeps its height turned: gestures ([mode] 2), a strip shorter than
     * any buttons' bar (a ROM not saying mode 2), or one at the bottom in landscape (tablet, 12L taskbar);
     * DisplayPolicy gives one bottom height for both. Else the buttons' bar by resources, [buttons].
     */
    @VisibleForTesting
    internal fun otherBar(now: NavBar, nowLandscape: Boolean, density: Float, mode: Int, buttons: () -> NavBar): NavBar {
        if (now == NavBar.NONE) return NavBar.NONE
        val bottomBothWays = mode == GESTURES ||
            (nowLandscape && now.bottom > 0) ||
            (!nowLandscape && now.bottom > 0 && now.bottom / density < STRIP_DP)
        return if (bottomBothWays) NavBar(maxOf(now.bottom, now.side), 0) else buttons()
    }

    // shorter than this, dp, is a gesture strip (buttons' bars are 40 dp or more)
    private const val STRIP_DP = 32

    @VisibleForTesting
    internal data class NavBar(val bottom: Int, val side: Int) {
        companion object {
            val NONE = NavBar(0, 0)

            fun of(landscape: Boolean, shortSidePx: Int, density: Float): NavBar {
                val res = Resources.getSystem()
                fun bool(name: String) = res.getIdentifier(name, "bool", "android").takeIf { it != 0 }?.let(res::getBoolean)
                fun dimen(name: String) = res.getIdentifier(name, "dimen", "android").takeIf { it != 0 }?.let(res::getDimensionPixelSize) ?: 0
                if (!landscape) return NavBar(dimen("navigation_bar_height"), 0)
                val moves = bool("config_navBarCanMove") != false && shortSidePx / density < TABLET_DP
                return if (moves) NavBar(0, dimen("navigation_bar_width")) else NavBar(dimen("navigation_bar_height_landscape"), 0)
            }

            // DisplayPolicy's shortSizeDp < 600 rule, not ScreenShape.WIDE_DP's of the width, though both are 600
            private const val TABLET_DP = 600
        }
    }

    /**
     * By the bottom bar's insets where there is one, which every ROM fills (some leave navigation_mode unwritten):
     * three buttons are tappable all over, a gesture bar is not ([gestureBar]); else by the setting.
     */
    fun gestureNavigation(ctx: Context, insets: WindowInsetsCompat? = null): Boolean =
        insets?.let {
            gestureBar(it.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom, it.getInsets(WindowInsetsCompat.Type.tappableElement()).bottom)
        } ?: (Settings.Secure.getInt(ctx.contentResolver, NAVIGATION_MODE, 0) == GESTURES)

    /** Null with no bar at the bottom; the IME's switcher frame over a gesture bar is taller than it, a hidden one's none. */
    @VisibleForTesting
    internal fun gestureBar(navigationBars: Int, tappable: Int): Boolean? =
        if (navigationBars <= 0) null else abs(tappable - navigationBars) > 1


    // Settings.Secure.NAVIGATION_MODE, hidden: 0 three buttons, 1 two, 2 gestures
    private const val NAVIGATION_MODE = "navigation_mode"
    @VisibleForTesting
    internal const val GESTURES = 2

    private fun realSize(ctx: Context): Point = Point().also {
        @Suppress("DEPRECATION")
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            ctx.windowManager.maximumWindowMetrics.bounds.let { b -> it.set(b.width(), b.height()) }
        } else {
            ctx.windowManager.defaultDisplay.getRealSize(it)
        }
    }

    fun requestedHeight(ctx: Context): Int = requestedHeight(screen(ctx))

    fun requestedHeight(s: Screen): Int =
        sizes().heightPx(s.heightPx, s.landscape, s.density, s.large)

    fun floatingBase(ctx: Context): Int = floatingBase(screen(ctx))

    fun floatingBase(s: Screen): Int = sizes().percentHeightPx(s.heightPx, s.widthPx, s.landscape)

    /**
     * Before the input view is measured, and on a settings page: errs to the app's side. InputView takes its own
     * height as it is measured.
     */
    fun predictedRoom(s: Screen, sizes: RustKeyboardSizes = sizes()): Int =
        RustKeyboardSizes.room(s.realHeightPx, s.statusBarPx, bottomSpace(s, sizes).first, flush = false)

    fun sidePadding(ctx: Context): Int = sidePadding(screen(ctx))

    fun sidePadding(s: Screen): Int = s.dp(sizes().sidePaddingDp(s.landscape))

    /** Px kept under the keys: in the place of [s]'s navigation bar, and over that. */
    fun bottomSpace(s: Screen, sizes: RustKeyboardSizes = sizes()): Pair<Int, Int> = sizes.bottomPx(s.landscape, s.imeNavPx, s.density)

    /**
     * The keys' distance from the screen's edge now, dp, by the portrait and the landscape number: where 自己调's sliders start.
     * [insets] a settings page's.
     */
    fun fromEdge(ctx: Context, insets: WindowInsetsCompat?): Pair<Int, Int> {
        val (both, turned) = held(ctx)
        val sizes = sizes()
        fun dp(landscape: Boolean): Int {
            // as held where that way up has this number, else the other; no way up has the portrait one on a wide screen
            val at = listOf(turned, !turned).firstOrNull { (if (it) both.second else both.first).landscape == landscape } ?: landscape
            val s = if (at) both.second else both.first
            val bar = if (at == turned) navUnder(ctx, insets) else navLast(ctx, at) ?: s.imeNavPx
            return sizes.fromEdgeDp(landscape, (bar / s.density).toDouble())
        }
        return dp(false) to dp(true)
    }

    /** 自己调's landscape number is the keyboard's upright too ([landscape]). */
    fun wideUpright(ctx: Context): Boolean = screens(ctx).first.landscape

    /** For a slider of 自己调 left alone, portrait and landscape: what is kept over the bar, -1 where the number is from the edge. */
    fun keptOver(): Pair<Int, Int> = sizes().let { it.keptOverDp(false) to it.keptOverDp(true) }

    /** 横屏时铺到刘海下面: turned, the keys reach under a cutout; off, InputView pads its side. */
    fun underCutout(): Boolean = ThemeManager.prefs.landscapeUnderCutout.getValue()

    /** The cutout's width left and right that InputView pads the keys by: turned, with [underCutout] off. */
    fun cutoutsBeside(ctx: Context, insets: WindowInsetsCompat): Pair<Int, Int> {
        return if (underCutout()) 0 to 0 else cutoutsTurned(ctx, insets)
    }

    /** The cutout's width left and right that the keys reach under, which the side area alone keeps clear of. */
    fun cutoutsUnder(ctx: Context, insets: WindowInsetsCompat): Pair<Int, Int> =
        if (underCutout()) cutoutsTurned(ctx, insets) else 0 to 0

    private fun cutoutsTurned(ctx: Context, insets: WindowInsetsCompat): Pair<Int, Int> {
        if (!landscape(ctx)) return 0 to 0
        val cutout = insets.getInsets(WindowInsetsCompat.Type.displayCutout())
        return cutout.left to cutout.right
    }

    /**
     * [room]: [predictedRoom] until the view has its own, with the [bar] told of under it. The app keeps its 120 dp where the
     * rows can give it.
     */
    fun keysHeight(ctx: Context, codeRowDp: Int, handle: Int = 0, room: Int? = null, bar: Int = 0, rows: Double = KeyboardHeightCap.DEFAULT_ROWS): Int {
        val s = screen(ctx).let { if (room == null) it else it.copy(imeNavPx = bar) }
        return keysHeight(s, codeRowDp, handle, KawaiiBarComponent.heightDp(ctx), room ?: predictedRoom(s), rows)
    }

    fun keysHeight(
        s: Screen,
        codeRowDp: Int,
        handle: Int = 0,
        barDp: Int = barDp(s),
        room: Int = predictedRoom(s),
        rows: Double = KeyboardHeightCap.DEFAULT_ROWS,
    ): Int = RustKeyboardSizes.keysHeight(
        requestedHeight(s),
        room,
        s.dp((barDp + codeRowDp).toDouble()),
        bottomSpace(s).second,
        handleHeight = handle,
        rows = rows,
        density = s.density,
    )

    fun barDp(s: Screen): Int = KawaiiBarComponent.heightDp(percent = SceneBar.heightPercent(s.landscape))

    fun keysWidth(ctx: Context): Int = keysWidth(screen(ctx))

    fun keysWidth(s: Screen): Int = s.widthPx - 2 * sidePadding(s)

    fun widthDp(s: Screen, floating: Boolean = KeyboardStyles.of(s).floating): Int {
        if (floating) return floatingSize(s).widthDp
        return (s.widthDp - 2 * sizes().sidePaddingDp(s.landscape)).toInt()
    }

    /** A pure function of [s] and the settings: known before layout (the insets only move it, FloatingPlacer). */
    fun floatingSize(s: Screen): FloatingKeyboard.Size =
        RustFloating.size(FloatingStore.widthDp(s.landscape), s.widthDp, floatingBase(s), floatingBounds(s))

    fun floatingBounds(s: Screen): FloatingKeyboard.Bounds {
        val codeRow = if (KawaiiBarComponent.codeRowFloats()) 0 else CodeRowHeight.STRIP_DP
        val bars = s.dp((barDp(s) + FloatingHandle.HEIGHT_DP + codeRow).toDouble())
        val mark = s.dp(FloatingPlacer.DOCK_MARK_DP.toDouble()).toFloat()
        // the navigation mode is not in Screen: the stacked room is the smaller, so a width that fits it fits either
        val room = RustFloating.room(s.realHeightPx.toFloat(), s.statusBarPx.toFloat(), s.imeNavPx.toFloat(), mark, overBar = false).toInt()
        return RustFloating.bounds(s.widthDp, widthDp(s, floating = false), floatingBase(s), bars, room)
    }
}
