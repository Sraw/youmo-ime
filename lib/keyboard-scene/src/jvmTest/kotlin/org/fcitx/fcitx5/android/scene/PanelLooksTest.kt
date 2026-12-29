/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.ThemeText.withStyle
import org.fcitx.fcitx5.android.scene.engine.PanelLooks
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Cascades
import org.fcitx.fcitx5.android.scene.theme.Theme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

// 060-render-p3 T7b: the panels, `clipboard`, `picker`, `editing`, `voice`, and the handwriting pad's ink
class PanelLooksTest {
    private val source = ThemeText.materialLightSource

    private fun theme(s: String): Theme = ThemeText.read(s)

    private fun looks(t: Theme = ThemeText.materialLight) = PanelLooks(Cascades(t))

    private fun argb(v: Long) = Argb(v.toInt())

    // material-light's colours
    private val keyText = argb(0xff37474f)
    private val clipboardEntry = argb(0xfffbfbfc)
    private val bar = argb(0xffe4e7e9)
    private val keyboard = argb(0xffeceff1)
    private val accent = argb(0xff5cb5ab)

    @Test
    fun theClipboardNotSetIsTheAppsOfBefore() {
        // ThemeColors.entryRadius's: half the keys' radius (4dp), flat or not
        val l = looks()
        assertEquals(PanelLooks.Clipboard(clipboardEntry, 2.0, false, keyText), l.clipboard(emptySet()))
        assertEquals(PanelLooks.Clipboard(clipboardEntry, 2.0, false, keyText), l.clipboard(setOf("flat", "dark", "landscape")))
        assertEquals(0.0, looks(theme(withStyle("<style select=\"key\" radius=\"0\"/>"))).clipboard(emptySet()).radiusDp)
        assertEquals(6.0, looks(theme(withStyle("<style select=\"key\" radius=\"12dp\"/>"))).clipboard(emptySet()).radiusDp)
        // a pill's keys, a pill
        assertTrue(looks(theme(withStyle("<style select=\"key\" radius=\"50%\"/>"))).clipboard(emptySet()).round)
    }

    @Test
    fun theClipboardATheme() {
        val t = theme(
            withStyle(
                "<style select=\"clipboard\" fill=\"@altKey\" radius=\"10dp\" color=\"#ff0000\"/>" +
                    "<style select=\"@dark clipboard\" fill=\"#000000\" radius=\"50%\"/>",
            ),
        )
        assertEquals(PanelLooks.Clipboard(argb(0xffdfe2e4), 10.0, false, argb(0xffff0000)), looks(t).clipboard(emptySet()))
        assertEquals(PanelLooks.Clipboard(argb(0xff000000), 0.0, true, argb(0xffff0000)), looks(t).clipboard(setOf("dark")))
        // a fill but a colour's (a picture, a gradient): the default
        val gradient = theme(withStyle("<style select=\"clipboard\" fill=\"linear(90deg, @key 0%, @altKey 100%)\"/>"))
        assertEquals(clipboardEntry, looks(gradient).clipboard(emptySet()).fill)
    }

    @Test
    fun thePickerNotSetIsTheAppsOfBefore() {
        val side = looks().picker(emptySet(), side = true)
        assertNull(side.fill)
        // PickerSideUi's: the bar's colour, its text the keys' at 60%; the one shown the keyboard's, the text whole
        assertEquals(PanelLooks.Categories(bar, argb(0x9937474f)), side.categories)
        assertEquals(PanelLooks.Categories(keyboard, keyText), side.selected)
        // PickerTabsUi's: on the bar's own, at 50%
        val tabs = looks().picker(setOf("dark"), side = false)
        assertEquals(PanelLooks.Categories(null, argb(0x8037474f)), tabs.categories)
        assertEquals(PanelLooks.Categories(null, keyText), tabs.selected)
    }

    @Test
    fun thePickerATheme() {
        val t = theme(
            withStyle(
                "<style select=\"picker\" fill=\"#101010\" color=\"#202020\"/>" +
                    "<style select=\"picker categories\" fill=\"#303030\"/>" +
                    "<style select=\"picker:selected categories\" fill=\"#404040\" color=\"#505050\"/>",
            ),
        )
        for (side in listOf(true, false)) {
            val p = looks(t).picker(emptySet(), side)
            assertEquals(argb(0xff101010), p.fill)
            // the picker's colour its categories', inherited
            assertEquals(PanelLooks.Categories(argb(0xff303030), argb(0xff202020)), p.categories)
            assertEquals(PanelLooks.Categories(argb(0xff404040), argb(0xff505050)), p.selected)
        }
        // the categories' alone set: the one shown as they are (a cascade), but what it sets of its own
        val plain = looks(theme(withStyle("<style select=\"picker categories\" fill=\"#303030\" color=\"#202020\"/>"))).picker(emptySet(), true)
        assertEquals(PanelLooks.Categories(argb(0xff303030), argb(0xff202020)), plain.selected)
        // the state written after the part, as the format documents it
        val after = looks(theme(withStyle("<style select=\"picker categories:selected\" fill=\"#404040\" color=\"#505050\"/>"))).picker(emptySet(), false)
        assertEquals(PanelLooks.Categories(argb(0xff404040), argb(0xff505050)), after.selected)
    }

    @Test
    fun theCategoryShownIsTheKeysTextOpaque() {
        // the app's alpha(1f) of before: a key text half seen, the one shown whole; the others at their fade
        val t = theme(source.replace("<color name=\"keyText\" value=\"#37474f\"/>", "<color name=\"keyText\" value=\"#80212121\"/>"))
        for (side in listOf(true, false)) {
            val p = looks(t).picker(emptySet(), side)
            assertEquals(argb(0xff212121), p.selected.color)
            assertEquals(if (side) PanelLooks.SIDE_FADE else PanelLooks.TAB_FADE, p.categories.color.value ushr 24)
        }
    }

    @Test
    fun theEditingPanelNotSetIsTheAppsOfBefore() {
        val e = looks().editing(emptySet())
        assertEquals(PanelLooks.Editing(null, null, false, 4.0), e)
        assertEquals(4.0, looks().editing(setOf("flat")).keyRadiusDp, "the keys' radius as set, flat or not")
        val t = theme(withStyle("<style select=\"editing\" fill=\"@accentKey\" radius=\"8.5dp\"/><style select=\"@landscape editing\" radius=\"50%\"/>"))
        assertEquals(PanelLooks.Editing(accent, 8.5, false, 4.0), looks(t).editing(emptySet()))
        assertEquals(PanelLooks.Editing(accent, 0.0, true, 4.0), looks(t).editing(setOf("landscape")))
        // pill keys, the buttons not set: pills too
        val pills = theme(withStyle("<style select=\"key\" radius=\"50%\"/>"))
        assertTrue(looks(pills).editing(emptySet()).round)
    }

    @Test
    fun theVoiceMaskNotSetIsTheAppsOfBefore() {
        // VoiceStyle.mask's: the keyboard's colour at 0xE0 of its alpha; the pill the accent at 0x29, its bars the accent
        assertEquals(PanelLooks.Voice(argb(0xe0eceff1), null, argb(0x295cb5ab), accent), looks().voice(emptySet()))
        assertEquals(argb(0x70123456), PanelLooks.mask(argb(0x80123456)), "0x80 × 0xE0 / 0xFF, truncated")
        val t = theme(
            withStyle(
                "<style select=\"voice\" fill=\"#80000000\" blur=\"25dp\" icon-color=\"#ff0000\"/>" +
                    "<style select=\"@dark voice\" blur=\"0\"/><style select=\"voice mic\" fill=\"@altKey\"/>",
            ),
        )
        // a theme's mask as it says, not made less translucent; the icon colour the mic's, inherited
        assertEquals(PanelLooks.Voice(argb(0x80000000), 25.0, argb(0xffdfe2e4), argb(0xffff0000)), looks(t).voice(emptySet()))
        assertEquals(0.0, looks(t).voice(setOf("dark")).blurDp)
    }

    // the ink of handwriting over the letters: the pad's style, the app's where none is set
    @Test
    fun theInkOverTheLettersIsThePadsStyle() {
        assertEquals(PanelLooks.Pad(null, null), looks().pad(emptySet()))
        val t = theme(withStyle("<style select=\"handwriting/pad\" ink-color=\"#ff0000\" ink-width=\"6dp\"/><style select=\"@dark handwriting/pad\" ink-color=\"@accentKey\"/>"))
        assertEquals(PanelLooks.Pad(argb(0xffff0000), 6.0), looks(t).pad(emptySet()))
        assertEquals(PanelLooks.Pad(accent, 6.0), looks(t).pad(setOf("dark")))
        // theme 3.0's look: the letters' (`.letter`), which the pad was
        assertEquals(PanelLooks.Pad(argb(0xff00ff00), null), looks(theme(withStyle("<style select=\"key.letter\" ink-color=\"#00ff00\"/>"))).pad(emptySet()))
    }
}
