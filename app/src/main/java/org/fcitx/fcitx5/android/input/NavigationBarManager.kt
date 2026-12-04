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
import org.fcitx.fcitx5.android.input.theme.ThemeColors
import org.fcitx.fcitx5.android.scene.look.BoardBase
import org.fcitx.fcitx5.android.utils.DeviceUtil

class NavigationBarManager {

    private var shouldUpdateNavbarForeground = false
    private var shouldUpdateNavbarBackground = false

    // the theme's `@one-handed`, `@split` navigation bar
    private var virtual = true
    private var placement: Set<String> = emptySet()

    // as the window last had them; the picture's bottom row that theme's alone
    private var barShown = false
    private var barRoomUnderKeys = true
    private var pictureBottom: Pair<Theme, Int>? = null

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

    private fun evaluateWithVirtualKeyboard(window: Window) {
        if (KeyboardStyles.floating(window.context)) {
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
            shouldUpdateNavbarBackground = NavbarTint.systemPaints(Build.VERSION.SDK_INT, DeviceUtil.isSamsungOneUI, barShown, barRoomUnderKeys)
        }
    }

    fun evaluate(window: Window, isVirtualKeyboard: Boolean) {
        virtual = isVirtualKeyboard
        val insets = ViewCompat.getRootWindowInsets(window.decorView)
        if (insets == null) {
            // not laid out yet: again once it is
            window.decorView.post { if (ViewCompat.getRootWindowInsets(window.decorView) != null) evaluate(window, virtual) }
        } else {
            barShown = insets.isVisible(WindowInsetsCompat.Type.navigationBars())
            barRoomUnderKeys = insets.getInsets(WindowInsetsCompat.Type.navigationBars()) != Insets.NONE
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

    fun place(window: Window, placement: Set<String>) {
        if (placement == this.placement) return
        this.placement = placement
        update(window)
    }

    fun picture(window: Window, theme: Theme, bottom: Int?) {
        val of = bottom?.let { theme to it }
        if (of == pictureBottom) return
        pictureBottom = of
        evaluate(window, virtual)
    }

    private fun update(window: Window) {
        val theme = ThemeManager.activeTheme
        // null, follow: the colour under the keys. Floating, the app's under it; the hardware keyboard's the theme's
        val floating = virtual && KeyboardStyles.floating(window.context)
        val set = if (floating) null else SceneWindow.navbar(theme, SceneWindow.scenes(window.context, theme, placement = if (virtual) placement else emptySet()))
        val look = ThemeManager.shownLook(theme)
        // the hardware keyboard's bar is under no picture of the keys
        val bottom = pictureBottom?.takeIf { virtual && it.first === theme }?.second
        val painted = if (shouldUpdateNavbarBackground) {
            NavbarTint.color(set, look.base == BoardBase.Picture, bottom, theme.backgroundColor, ThemeColors.board(look.palette, look.keys))
        } else {
            null
        }
        if (shouldUpdateNavbarForeground) {
            WindowCompat.getInsetsController(window, window.decorView)
                .isAppearanceLightNavigationBars = (painted ?: set)?.let(SceneWindow::darkButtonsOn) ?: !theme.isDark
        }
        painted?.let { window.setNavbarBackgroundColor(it) }
    }
}
