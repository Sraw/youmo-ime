/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.engine.PanelLooks
import org.fcitx.fcitx5.android.scene.look.LookDefaults
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.Palette
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Cascades
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.fcitx.fcitx5.android.scene.theme.ThemeReader
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.zip.ZipFile
import kotlin.math.pow

/**
 * The symbol panel's category shown told from the others at a glance in every built-in theme, as the app draws it: the
 * packs from their files, the 3.0 colour themes as LookTheme writes them (the web reads their files, held alike here).
 */
class PickerCategoryShownTest {

    private fun read(text: String): Theme = (ThemeReader.theme(text, maxStyles = LookTheme.MAX_STYLES) as Parsed.Ok).value

    private val packs: Map<String, Theme> by lazy {
        File("src/main/res/raw").listFiles { f -> f.name.startsWith("builtin_theme_") && f.name.endsWith(".theme") }!!
            .associate { f -> f.name to read(ZipFile(f).use { z -> z.getInputStream(z.getEntry("theme.xml")).bufferedReader().readText() }) }
            .also { assertTrue("no built-in packs under src/main/res/raw", it.isNotEmpty()) }
    }

    private val files: Map<String, Theme> by lazy {
        File("../lib/keyboard-scene/src/commonMain/themes").listFiles { f -> f.name.endsWith(".xml") }!!
            .associate { f -> f.name to read(f.readText()) }
            .also { assertTrue("no built-in themes under lib/keyboard-scene", it.isNotEmpty()) }
    }

    @Test
    @Uat("PAN-44")
    fun everyBuiltInPackShowsItsCategory() = packs.forEach { (name, theme) -> stands(name, theme) }

    @Test
    @Uat("PAN-44")
    fun everyBuiltInColourThemeShowsItsCategoryAsTheAppWritesIt() = files.forEach { (name, file) ->
        stands(name, file)
        for (dark in file.variants) {
            val theme = file.variant(dark)
            stands("$name as LookTheme writes it", read(LookTheme.xml(LookDefaults.look(palette(theme)), theme.name, dark)).variant(dark))
        }
    }

    private fun stands(name: String, file: Theme) {
        for (dark in file.variants) {
            val theme = file.variant(dark)
            val ground = BarLook.over(theme.colors["keyboard"] ?: Argb.TRANSPARENT, Argb(if (dark) BLACK else WHITE))
            for (side in listOf(true, false)) {
                val look = PanelLooks(Cascades(theme)).picker(emptySet(), side)
                val under = BarLook.over(look.categories.fill ?: theme.colors.getValue("bar"), ground)
                val shown = BarLook.over(look.selected.fill ?: Argb.TRANSPARENT, under)
                val what = "$name ${if (dark) "dark" else "light"} ${if (side) "side" else "tabs"}"
                assertTrue("$what: the one shown $shown on $under", contrast(shown, under) >= MIN_FILL)
                assertTrue("$what: its text on it", contrast(BarLook.over(look.selected.color, shown), shown) >= MIN_TEXT)
            }
        }
    }

    // a 3.0 palette of a theme's 24 colours, as LookThemeTest's
    private fun palette(t: Theme): Palette {
        fun c(n: String) = t.colors.getValue(n).value
        return Palette(
            c("background"), c("bar"), c("keyboard"), c("key"), c("keyText"), c("candidateText"), c("candidateLabel"),
            c("candidateComment"), c("altKey"), c("altKeyText"), c("accentKey"), c("accentKeyText"), c("keyPressHighlight"),
            c("keyShadow"), c("popupBackground"), c("popupText"), c("spaceBar"), c("divider"), c("clipboardEntry"),
            c("genericActiveBackground"), c("genericActiveForeground"), c("keyBorder"), c("keyHint"), c("toolbarIcon"),
        )
    }

    // WCAG 2's
    private fun contrast(a: Argb, b: Argb): Double {
        fun channel(c: Int) = (c / FULL).let { if (it <= KNEE) it / SLOPE else ((it + OFFSET) / (1 + OFFSET)).pow(GAMMA) }
        fun luminance(c: Argb) = R * channel(c.red) + G * channel(c.green) + B * channel(c.blue)
        val (hi, lo) = listOf(luminance(a), luminance(b)).sortedDescending()
        return (hi + FLARE) / (lo + FLARE)
    }

    private companion object {
        // the edit menu's cell in focus against the others' (BuiltinThemeEquivalenceTest), a little less: a bold label helps
        const val MIN_FILL = 1.5

        // Return's own pair in the 3.0 themes (amoled-black's 1.87 to 1)
        const val MIN_TEXT = 1.8
        const val WHITE = 0xFFFFFFFF.toInt()
        const val BLACK = 0xFF000000.toInt()
        const val FULL = 255.0
        const val KNEE = 0.03928
        const val SLOPE = 12.92
        const val OFFSET = 0.055
        const val GAMMA = 2.4
        const val R = 0.2126
        const val G = 0.7152
        const val B = 0.0722
        const val FLARE = 0.05
    }
}
