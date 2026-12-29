/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.ThemeText.withStyle
import org.fcitx.fcitx5.android.scene.engine.WindowLooks
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Cascades
import org.fcitx.fcitx5.android.scene.theme.Theme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

// 060-render-p3 T7a: the window round the keys, `frame`, `handle`, `side-button`, `navbar`
class WindowLooksTest {
    private fun theme(s: String): Theme = ThemeText.read(s)

    private fun looks(t: Theme = ThemeText.materialLight) = WindowLooks(Cascades(t))

    private fun argb(v: Long) = Argb(v.toInt())

    @Test
    fun theFrameNotSetIsAsRoundAsTheKeysOnTheirMargins() {
        // material-light: keys 4dp round, 7dp by 3dp of margin, 4dp by 3dp turned; drawn flat, square
        val l = looks()
        assertEquals(WindowLooks.Frame(7.0, false, null, 6.0, null), l.frame(emptySet()))
        assertEquals(7.0, l.frame(setOf("landscape")).radiusDp)
        assertEquals(3.0, l.frame(setOf("flat")).radiusDp, "flat: the margin alone")
        assertEquals(3.0, l.frame(setOf("flat", "landscape", "dark")).radiusDp)
        // keys square (直角): the frame too, flat or not
        val square = looks(theme(withStyle("<style select=\"key\" radius=\"0\"/>")))
        assertEquals(0.0, square.frame(emptySet()).radiusDp)
        assertEquals(0.0, square.frame(setOf("flat")).radiusDp)
        // the corner the most round of the four, the least of the four margins
        val uneven = looks(theme(withStyle("<style select=\"key\" radius=\"2dp 9dp 0 0\" inset=\"5dp 6dp 1dp 8dp\"/>")))
        assertEquals(10.0, uneven.frame(emptySet()).radiusDp)
        // a pill's radius no window knows: the margin
        assertEquals(3.0, looks(theme(withStyle("<style select=\"key\" radius=\"50%\"/>"))).frame(emptySet()).radiusDp)
        // a theme's letters, not its other keys
        assertEquals(7.0, looks(theme(withStyle("<style select=\"key.function\" radius=\"12dp\"/>"))).frame(emptySet()).radiusDp)
        assertEquals(15.0, looks(theme(withStyle("<style select=\"@floating key.letter\" radius=\"12dp\"/>"))).frame(emptySet()).radiusDp)
    }

    @Test
    fun theFrameATheme() {
        val t = theme(
            withStyle(
                "<style select=\"frame\" radius=\"12dp\" border=\"2dp @keyText\" shadow=\"0 0 10dp #80ff0000\"/>" +
                    "<style select=\"@landscape frame\" radius=\"50%\" shadow=\"none\" border=\"none\"/>",
            ),
        )
        val l = looks(t)
        assertEquals(WindowLooks.Frame(12.0, false, WindowLooks.Line(2.0, argb(0xff37474f)), 10.0, argb(0x80ff0000)), l.frame(emptySet()))
        assertEquals(WindowLooks.Frame(0.0, true, null, 0.0, null), l.frame(setOf("landscape")))
        // under @floating, whatever the scenes say
        val floating = looks(theme(withStyle("<style select=\"@floating frame\" radius=\"9dp\"/>")))
        assertEquals(9.0, floating.frame(emptySet()).radiusDp)
    }

    @Test
    fun theHandleNotSetIsTheAppsOfBefore() {
        val l = looks()
        // the bar's #e4e7e9 with 10% of the text's #37474f, each channel rounded: 228-17.3, 231-16, 233-15.4
        val strip = Argb.of(0xff, 211, 215, 218)
        val grip = argb(0xff7a858a)
        assertEquals(WindowLooks.Handle(strip, grip, grip, 36.0, 4.0), l.handle(emptySet(), top = true))
        assertEquals(WindowLooks.Handle(null, grip, grip, 36.0, 4.0), l.handle(emptySet(), top = false))
        // a light bar with dark text: a little darker; a dark bar with light text: a little lighter (FloatingKeyboardTest's of 0.5.2)
        assertEquals(argb(0xFFE6E6E6), WindowLooks.handleColor(argb(0xFFFFFFFF), argb(0xFF000000)))
        assertEquals(argb(0xFF1A1A1A), WindowLooks.handleColor(argb(0xFF000000), argb(0xFFFFFFFF)))
        assertEquals(argb(0x80F2ECE9), WindowLooks.handleColor(argb(0x80FFFFFF), argb(0x00804020)))
        // the bar's alpha kept (a mix() would mix it to the text's)
        val see = Argb.of(0x40, 0, 0, 0)
        assertEquals(Argb.of(0x40, 26, 26, 26), WindowLooks.handleColor(see, Argb.of(0xff, 255, 255, 255)))
    }

    @Test
    fun theHandleATheme() {
        val t = theme(
            withStyle(
                "<style select=\"handle\" fill=\"@keyboard\" color=\"#ff0000\" icon-color=\"#00ff00\" width=\"48dp\" height=\"6dp\"/>" +
                    "<style select=\"@dark handle\" color=\"#0000ff\"/>",
            ),
        )
        val l = looks(t)
        val keyboard = t.colors.getValue("keyboard")
        assertEquals(WindowLooks.Handle(keyboard, argb(0xffff0000), argb(0xff00ff00), 48.0, 6.0), l.handle(emptySet(), top = true))
        assertEquals(keyboard, l.handle(emptySet(), top = false).fill, "the bottom one's set too")
        assertEquals(argb(0xff0000ff), l.handle(setOf("dark"), top = true).color)
        // the dock button's icon the grip's where not set
        assertEquals(argb(0xffff0000), looks(theme(withStyle("<style select=\"handle\" color=\"#ff0000\"/>"))).handle(emptySet(), true).iconColor)
    }

    @Test
    fun aSideButton() {
        val plain = looks().sideButton(setOf("one-handed"))
        assertEquals(WindowLooks.SideButton(null, argb(0xff7a858a), true, 0.0, false, argb(0x1f000000)), plain)
        val t = theme(withStyle("<style select=\"side-button\" fill=\"@key\" icon-color=\"@keyText\" shape=\"rect\" radius=\"8dp\" overlay=\"#33000000\"/>"))
        assertEquals(
            WindowLooks.SideButton(t.colors.getValue("key"), argb(0xff37474f), false, 8.0, false, argb(0x33000000)),
            looks(t).sideButton(setOf("one-handed")),
        )
        // pressed as a key is: `side-button:pressed`'s overlay over `side-button`'s, either alone too
        val pressed = theme(withStyle("<style select=\"side-button:pressed\" overlay=\"#44000000\"/>"))
        assertEquals(argb(0x44000000), looks(pressed).sideButton(emptySet()).pressed)
        val both = theme(
            withStyle("<style select=\"side-button:pressed\" overlay=\"#44000000\"/><style select=\"side-button\" overlay=\"#33000000\"/>"),
        )
        assertEquals(argb(0x44000000), looks(both).sideButton(emptySet()).pressed, "the state's, more specific, wins")
        // a shape but circle, rect, bar (a key's path, the bubble): the circle it is unset
        for (shape in listOf("path(M0 0 L1 0 L1 1 Z)", "bubble")) {
            val style = withStyle("<style select=\"side-button\" shape=\"$shape\"/>")
            assertTrue(looks(theme(style)).sideButton(emptySet()).circle, shape)
        }
        assertFalse(looks(theme(withStyle("<style select=\"side-button\" shape=\"bar\"/>"))).sideButton(emptySet()).circle)
    }

    @Test
    fun theNavigationBarFollowsUnlessSet() {
        assertNull(looks().navbar(emptySet()))
        val t = theme(withStyle("<style select=\"navbar\" color=\"@bar\"/><style select=\"@landscape navbar\" color=\"follow\"/>"))
        assertEquals(t.colors.getValue("bar"), looks(t).navbar(emptySet()))
        assertNull(looks(t).navbar(setOf("landscape")), "follow, later, wins")
    }

    @Test
    fun theKeyboardsBottomIsTheOneColourItsFillLaysThere() {
        val material = ThemeText.materialLight
        assertEquals(material.colors.getValue("background"), looks().keyboardBottom(emptySet()))
        assertEquals(material.colors.getValue("keyboard"), looks().keyboardBottom(setOf("flat")))
        fun bottom(fill: String) = looks(theme(withStyle("<style select=\"keyboard\" fill=\"$fill\"/>"))).keyboardBottom(emptySet())
        assertEquals(argb(0x80202830), bottom("#80202830"))
        assertNull(bottom("transparent"), "nothing laid: what is under it shows")
        assertNull(bottom("picture"), "the picture seen through")
        assertEquals(argb(0x40ff0000), bottom("picture(0dp, 90%, #40ff0000)"), "the colour laid over the picture")
        assertNull(bottom("image(k.png, 1 1 1 1)"))
        assertEquals(argb(0xff00ff00), bottom("image(k.png, 1 1 1 1, #00ff00)"))
        // to the bottom, its last stop; to the top, its first; across, the middle's
        assertEquals(argb(0xff0000ff), bottom("linear(180deg, #ff0000 0%, #0000ff 100%)"))
        assertEquals(argb(0xff0000ff), bottom("linear(180deg, #ff0000 0%, #0000ff 60%)"), "past the last stop")
        assertEquals(argb(0xffff0000), bottom("linear(0deg, #ff0000 0%, #0000ff 100%)"))
        assertEquals(argb(0xff00ff00), bottom("linear(90deg, #ff0000 0%, #00ff00 50%, #0000ff 100%)"))
        assertEquals(argb(0xff00ff00), bottom("linear(180deg, #ff0000 0%, #0000ff 80%, #00ff00 40%)"), "a stop out of order moved up to the one before, as drawn")
        assertEquals(argb(0xff000064), bottom("linear(90deg, #000000 0%, #0000c8 100%)"))
        // slanted 45deg toward the bottom right: three quarters along on a square
        assertEquals(argb(0xff4000bf), bottom("linear(135deg, #ff0000 0%, #0000ff 100%)"))
    }
}
