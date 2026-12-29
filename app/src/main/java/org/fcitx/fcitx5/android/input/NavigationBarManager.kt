/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2024-2025 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input

import android.graphics.Color
import android.os.Build
import android.view.Window
import androidx.annotation.ColorInt
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneWindow
import org.fcitx.fcitx5.android.input.theme.NavbarTint
import org.fcitx.fcitx5.android.utils.DeviceUtil

class NavigationBarManager(
    /** 悬浮语音键盘 is up: over the app as the floating keyboard is. */
    private val overApp: () -> Boolean = { false },
) {

    private var shouldUpdateNavbarForeground = false
    private var shouldUpdateNavbarBackground = false

    // the theme's `@one-handed`, `@split` navigation bar
    private var virtual = true
    private var placement: Set<String> = emptySet()

    // as the window last had them; the picture's bottom row that theme's alone
    private var evaluated = false
    private var bar = Bar(shown = false, roomUnderKeys = true)
    private var pictureBottom: PictureBottom? = null

    private data class PictureBottom(val theme: Theme, val color: Int)

    private fun Window.useSystemNavbarBackground(enabled: Boolean) {
        // 35+ enforces edge to edge and we must draw behind navbar
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.VANILLA_ICE_CREAM) {
            WindowCompat.setDecorFitsSystemWindows(this, enabled)
        }
    }

    private fun Window.setNavbarBackgroundColor(@ColorInt color: Int) {
        /**
         * Why on earth does it deprecated? It says
         * https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r3/core/java/android/view/Window.java#2720
         * "If the app targets VANILLA_ICE_CREAM or above, the color will be transparent and cannot be changed"
         * but it's only true on 35+. Older versions still need this.
         */
        @Suppress("DEPRECATION")
        navigationBarColor = color
    }

    private fun Window.enforceNavbarContrast(enforced: Boolean) {
        isNavigationBarContrastEnforced = enforced
    }

    private fun floats(window: Window) = overApp() || KeyboardStyles.floating(window.context)

    private fun evaluateWithVirtualKeyboard(window: Window) {
        if (floats(window)) {
            // floating, the app is under the bar, not the keyboard: the system's
            shouldUpdateNavbarForeground = false
            shouldUpdateNavbarBackground = false
            window.useSystemNavbarBackground(true)
            window.enforceNavbarContrast(true)
        } else {
            shouldUpdateNavbarForeground = true
            shouldUpdateNavbarBackground = false
            window.useSystemNavbarBackground(false)
            window.setNavbarBackgroundColor(Color.TRANSPARENT)
            window.enforceNavbarContrast(false)
            shouldUpdateNavbarBackground = NavbarTint.systemPaints(Build.VERSION.SDK_INT, DeviceUtil.isSamsungOneUI, bar.shown, bar.roomUnderKeys)
        }
    }

    // null before the window is laid out
    private fun readBar(window: Window): Bar? {
        val insets = ViewCompat.getRootWindowInsets(window.decorView) ?: return null
        return Bar(
            shown = insets.isVisible(WindowInsetsCompat.Type.navigationBars()),
            roomUnderKeys = insets.getInsets(WindowInsetsCompat.Type.navigationBars()) != Insets.NONE,
        )
    }

    fun evaluate(window: Window, isVirtualKeyboard: Boolean) {
        evaluated = true
        virtual = isVirtualKeyboard
        val read = readBar(window)
        if (read == null) {
            // not laid out yet: again once it is
            window.decorView.post { if (ViewCompat.getRootWindowInsets(window.decorView) != null) evaluate(window, virtual) }
        } else {
            bar = read
        }
        if (isVirtualKeyboard) {
            evaluateWithVirtualKeyboard(window)
        } else {
            // always color navbar to avoid CandidatesView being drawn behind it
            shouldUpdateNavbarForeground = true
            shouldUpdateNavbarBackground = true
            window.useSystemNavbarBackground(true)
            window.enforceNavbarContrast(false)
        }
        update(window)
    }

    /** The board placed, or the window's insets changed (gestures or buttons, a bar shown or hidden): whether the system paints the bar may too. */
    fun place(window: Window, placement: Set<String>) {
        val read = readBar(window) ?: bar
        val step = placing(bar, read, evaluated, placement != this.placement)
        bar = read
        if (step == Placing.None) return
        this.placement = placement
        if (step == Placing.Evaluate) evaluate(window, virtual) else update(window)
    }

    fun picture(window: Window, theme: Theme, bottom: Int?) {
        val of = bottom?.let { PictureBottom(theme, it) }
        if (of == pictureBottom) return
        pictureBottom = of
        evaluate(window, virtual)
    }

    private fun update(window: Window) {
        val theme = ThemeManager.activeTheme
        // null, follow: the colour under the keys. Floating, the app's under it; the hardware keyboard's the theme's
        val floating = virtual && floats(window)
        val scenes = SceneWindow.scenes(window.context, theme, placement = if (virtual) placement else emptySet())
        val set = if (floating) null else SceneWindow.navbar(theme, scenes)
        // the hardware keyboard's bar is under no keys, nor picture of them
        val keys = if (virtual) SceneWindow.keyboardBottom(theme, scenes) else null
        val bottom = pictureBottom?.takeIf { virtual && it.theme == theme }?.color
        val under = NavbarTint.color(set, keys, NavbarTint.base(board = SceneWindow.board(theme), pictureBottom = bottom, background = theme.backgroundColor))
        if (shouldUpdateNavbarForeground) {
            WindowCompat.getInsetsController(window, window.decorView).isAppearanceLightNavigationBars = SceneWindow.darkButtonsOn(under)
        }
        if (shouldUpdateNavbarBackground) window.setNavbarBackgroundColor(under)
    }

    /** The navigation bar as the window's insets have it: shown or hidden, room made under the keys or not. */
    internal data class Bar(val shown: Boolean, val roomUnderKeys: Boolean)

    internal enum class Placing { None, Update, Evaluate }

    internal companion object {
        // the bar read anew is evaluated only once there is an evaluation to redo: the first sets the window up itself
        fun placing(was: Bar, now: Bar, evaluated: Boolean, placementChanged: Boolean): Placing = when {
            now != was && evaluated -> Placing.Evaluate
            placementChanged -> Placing.Update
            else -> Placing.None
        }
    }
}
