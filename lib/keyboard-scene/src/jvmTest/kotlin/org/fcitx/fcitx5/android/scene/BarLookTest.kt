/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.ThemeText.theme
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.engine.CandidateLook
import org.fcitx.fcitx5.android.scene.engine.PreeditLook
import org.fcitx.fcitx5.android.scene.engine.ToolIconRule
import org.fcitx.fcitx5.android.scene.engine.ToolbarLook
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Cascades
import org.fcitx.fcitx5.android.scene.theme.Inset
import org.fcitx.fcitx5.android.scene.theme.Radius
import org.fcitx.fcitx5.android.scene.theme.Theme
import java.io.File
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

// 060-render-p3 T6a: the candidate bar and the expanded candidates (BarLook)
class BarLookTest {
    private fun look(t: Theme = ThemeText.materialLight, scenes: Set<String> = emptySet(), block: Boolean = true) = BarLook.of(Cascades(t), scenes, block)

    private fun argb(v: Long) = Argb(v.toInt())

    // material-light's colours (its <colors>)
    private val text = argb(0xFF37474F)
    private val comment = argb(0xFF7A858A)
    private val press = argb(0x1F000000)
    private val activeBackground = argb(0xFF80CBC4)

    // the candidates' words black: read on any block darker than its bar
    private val black = "<style select=\"candidate\" color=\"#000000\"/>"

    @Test
    fun noneSetIsTheBarAsTheAppDrewIt() {
        val l = look()
        val plain = CandidateLook(fill = null, pressed = press, color = text, labelColor = text, commentColor = comment, font = null, weight = null)
        assertEquals(plain, l.plain)
        assertEquals(plain, look(block = false).first, "首选加底色 off: the first as the others")
        assertEquals(plain.copy(fill = l.first.fill, radius = BarLook.BLOCK_RADIUS, inset = BarLook.BLOCK_INSET), l.first, "else the block alone")
        val chosen = CandidateLook(activeBackground, press, text, text, text, null, null)
        assertEquals(chosen, l.selected, "selected: the active colours, its comment too")
        assertEquals(chosen, l.firstSelected)
        assertNull(l.base, "material-light's bar transparent: the keyboard's base")
        assertEquals(Radius(List(4) { 0.0 }), l.radius)
        assertEquals(Inset(0.0, 0.0, 0.0, 0.0), l.inset)
        assertNull(l.padding, "the app's, of 候选字号")
        assertEquals(0.0, l.gapDp)
        assertNull(l.labelStyle, "the place's own")
        assertEquals(press, l.divider, "material-light's divider: #1f000000")
        assertNull(l.panel, "panel transparent: the keyboard's base")
        // LookTheme's flat keyboard: the panel the bar's colour (ThemeColors.panel's)
        assertEquals(argb(0xFFE4E7E9), look(theme("<style select=\"@flat panel\" fill=\"@bar\"/>"), setOf("flat")).panel)
        assertNull(look(theme("<style select=\"@flat panel\" fill=\"@bar\"/>")).panel)
    }

    @Test
    fun aThemesCandidatesRead() {
        val t = theme(
            "<style select=\"bar\" fill=\"#ff102030\"/>",
            "<style select=\"candidate\" fill=\"#ffffffff\" radius=\"50%\" inset=\"6dp 2dp\" padding=\"0 12dp 0 10dp\" gap=\"4dp\" label-style=\"dot\" color=\"#ff111111\" font=\"system\" weight=\"700\"/>",
            "<style select=\"candidate:first\" fill=\"@accentKey\" color=\"#ffffffff\"/>",
            "<style select=\"candidate label\" color=\"#ff222222\"/>",
            "<style select=\"candidate:first comment\" color=\"#ff333333\"/>",
            "<style select=\"candidate:selected\" fill=\"#ff444444\"/>",
            "<style select=\"candidate:pressed\" overlay=\"#40000000\"/>",
            "<style select=\"candidates-divider\" fill=\"transparent\"/>",
            "<style select=\"candidates-panel\" fill=\"#ff555555\"/>",
        )
        val l = look(t)
        assertEquals(BarLook.Base.Solid(argb(0xFF102030)), l.base)
        assertEquals(Radius(List(4) { 0.0 }, half = true), l.radius, "a pill")
        assertEquals(Inset(6.0, 2.0, 6.0, 2.0), l.inset)
        assertEquals(Inset(0.0, 12.0, 0.0, 10.0), l.padding)
        assertEquals(4.0, l.gapDp)
        assertEquals(BarLook.LabelStyle.Dot, l.labelStyle)
        assertNull(l.divider, "transparent: none drawn")
        assertEquals(argb(0xFF555555), l.panel)
        val pressed = argb(0x40000000)
        assertEquals(CandidateLook(argb(0xFFFFFFFF), pressed, argb(0xFF111111), argb(0xFF222222), argb(0xFF111111), "system", 700), l.plain, "the comment the words' colour, inherited")
        // the first: its own fill and words' colour; the comment's of :first comment; the label's of its part
        val accent = t.colors.getValue("accentKey")
        assertEquals(CandidateLook(accent, pressed, argb(0xFFFFFFFF), argb(0xFF222222), argb(0xFF333333), "system", 700), l.first)
        // selected: only what a style naming :selected sets; else the active colours
        val active = t.colors.getValue("genericActiveForeground")
        assertEquals(CandidateLook(argb(0xFF444444), pressed, active, active, active, "system", 700), l.selected)
        assertEquals(argb(0xFF444444), l.firstSelected.fill)
        assertEquals(l.candidate(first = true, selected = false), l.first)
        assertEquals(l.candidate(first = false, selected = true), l.selected)
        // the first pressed: its own overlay where a style names it
        val firstPressed = look(theme("<style select=\"candidate:pressed\" overlay=\"#40000000\"/>", "<style select=\"candidate:first:pressed\" overlay=\"#60ffffff\"/>"))
        assertEquals(argb(0x60FFFFFF), firstPressed.first.pressed)
        assertEquals(argb(0x40000000), firstPressed.plain.pressed)
    }

    // 首选加底色: the accent's tint, rounded and inset on a bar of square candidates
    @Test
    @Uat("KB-127")
    fun theFirstHasABlockWhereTheThemeSetsItNone() {
        val l = look()
        assertEquals(argb(0x475CB5AB), l.first.fill, "material-light's accent #5cb5ab at 28%")
        assertEquals(Radius(List(4) { 8.0 }), l.first.radius)
        assertEquals(Inset(5.0, 1.0, 5.0, 1.0), l.first.inset)
        assertNull(l.plain.fill)
        assertNull(l.plain.radius, "the others the bar's shape")
        assertEquals(l.selected, look(block = false).selected, "selected (the window's cursor) as ever")
        assertEquals(l.firstSelected, look(block = false).firstSelected)
        assertEquals(text, l.first.color, "the text untouched")
    }

    // deep-blue's accent #2196f3 at 28% on its #1565c0 is 1.197 to 1: the words' white at 14% instead
    @Test
    @Uat("KB-127")
    fun theBlockIsTheTextsTintWhereTheAccentIsNotSeen() {
        val blue = look(ThemeText.read(builtIn("deep-blue.xml")).variant(true))
        assertEquals(argb(0x24FFFFFF), blue.first.fill)
        // behind the bar: its own colour where it has one; black words, read on a darker block
        val near = look(theme("<style select=\"bar\" fill=\"#5cb5ab\"/>", black))
        assertEquals(argb(0x24000000), near.first.fill, "the accent on itself: the words' black at 14%")
        // the plain words' colour, not the first's own: a highlight colour is often near the bar's
        val white = look(theme("<style select=\"bar\" fill=\"#5cb5ab\"/>", black, "<style select=\"candidate:first\" color=\"#ffffff\"/>"))
        assertEquals(argb(0x24000000), white.first.fill)
        // a translucent bar taken over the keyboard's fill: #405cb5ab over #5cb5ab is the accent's own colour
        assertEquals(argb(0x24000000), look(theme("<style select=\"keyboard\" fill=\"#5cb5ab\"/>", "<style select=\"bar\" fill=\"#405cb5ab\"/>", black)).first.fill)
        // a translucent keyboard taken over the background: #105cb5ab over #eceff1 is near it, the accent seen (taken as #5cb5ab: none)
        assertEquals(argb(0x475CB5AB), look(theme("<style select=\"keyboard\" fill=\"#105cb5ab\"/>")).first.fill)
    }

    // the first's words on the block keep 3:1, or no worse than on the bar where that was lower: a lighter tint, else none
    @Test
    @Uat("KB-127")
    fun theFirstsWordsReadOnTheBlock() {
        val words = look().plain.copy(color = argb(0xFF00796B))
        // #263238 at 28% puts #00796b's 4.61 on #eceff1 under 3; at 22% (×0.8) 3.06
        val lighter = BarLook.blocked(words, argb(0xFF263238), argb(0xFFECEFF1), argb(0xFF37474F))
        assertEquals(argb(0x39263238), lighter.fill)
        // #ff6f00 is 2.6 on the bar: any tint darker under it is worse, none seen kept it
        assertNull(look(theme("<style select=\"candidate:first\" color=\"#ff6f00\"/>")).first.fill)
        // #37474f on #5cb5ab: the accent unseen, its own tint takes it under 3
        val none = look(theme("<style select=\"bar\" fill=\"#5cb5ab\"/>"))
        assertNull(none.first.fill)
        assertNull(none.first.radius, "no block, no shape of its own")
    }

    // every built-in theme's block seen against what is behind its bar, and its words read on it
    @Test
    @Uat("KB-127")
    fun theBuiltInThemesBlocksAreSeen() {
        for (file in listOf("monet.xml", "material.xml", "pixel.xml", "nord.xml", "deep-blue.xml", "monokai.xml", "amoled-black.xml")) {
            val read = ThemeText.read(builtIn(file))
            for (dark in read.variants) {
                val theme = read.variant(dark)
                val l = look(theme)
                val behind = theme.colors.getValue("background")
                val block = over(l.first.fill!!, behind)
                val what = "$file ${if (dark) "dark" else "light"}"
                assertTrue(contrast(block, behind) >= 1.2, "$what: ${l.first.fill} on $behind, ${contrast(block, behind)} to 1")
                // 3:1, or no worse than on the bar where that was lower
                val floor = minOf(3.0, contrast(l.first.color, behind)) - 0.01
                assertTrue(contrast(l.first.color, block) >= floor, "$what: its words on it ${contrast(l.first.color, block)} to 1")
            }
        }
    }

    // a theme's own fill on the first, or on every candidate, is its look: no block over it; transparent is none
    @Test
    @Uat("KB-129")
    fun aThemesOwnFirstFillIsKeptAndTransparentIsNone() {
        assertEquals(argb(0xFF00897B), look(theme("<style select=\"candidate:first\" fill=\"#00897b\"/>")).first.fill)
        assertEquals(argb(0xFF00897B), look(theme("<style select=\"candidate:first\" fill=\"#00897b\"/>"), block = false).first.fill, "the switch is the app's block's")
        val none = look(theme("<style select=\"candidate:first\" fill=\"transparent\"/>"))
        assertNull(none.first.fill)
        assertNull(none.first.radius)
        assertEquals(argb(0xFFFFFFFF), look(theme("<style select=\"candidate\" fill=\"#ffffff\"/>")).first.fill, "every candidate filled: the theme's")
        // a colour alone (a skin's highlighted words): the block under it
        assertEquals(argb(0x475CB5AB), look(theme("<style select=\"candidate:first\" color=\"#bf360c\"/>")).first.fill)
    }

    @Test
    @Uat("KB-130")
    fun theBlockTakesTheCandidatesOwnShape() {
        val l = look(theme("<style select=\"candidate\" radius=\"50%\" inset=\"6dp 2dp\"/>"))
        assertEquals(argb(0x475CB5AB), l.first.fill)
        assertNull(l.first.radius, "the bar's pill")
        assertNull(l.first.inset)
    }

    private fun builtIn(name: String) = File(System.getProperty("scene.testData"), "../../commonMain/themes/$name").readText()

    private fun over(top: Argb, under: Argb): Argb {
        val a = top.alpha / 255.0
        fun mix(t: Int, u: Int) = (t * a + u * (1 - a)).roundToInt()
        return Argb.of(255, mix(top.red, under.red), mix(top.green, under.green), mix(top.blue, under.blue))
    }

    private fun contrast(x: Argb, y: Argb): Double {
        fun lin(v: Int) = (v / 255.0).let { if (it <= 0.04045) it / 12.92 else ((it + 0.055) / 1.055).pow(2.4) }
        fun lum(c: Argb) = 0.2126 * lin(c.red) + 0.7152 * lin(c.green) + 0.0722 * lin(c.blue)
        return (maxOf(lum(x), lum(y)) + 0.05) / (minOf(lum(x), lum(y)) + 0.05)
    }

    @Test
    fun aPartTakesTheWordsColourUnlessItsOwnIsSet() {
        // as CSS inherits a colour: a theme colouring a candidate colours its number and comment too
        val l = look(theme("<style select=\"candidate\" color=\"#ff111111\"/>"))
        assertEquals(List(3) { argb(0xFF111111) }, listOf(l.plain.color, l.plain.labelColor, l.plain.commentColor))
        // its own, kept; none set anywhere: theme 3.0's three colours (noneSetIsTheBarAsTheAppDrewIt)
        val own = look(theme("<style select=\"candidate\" color=\"#ff111111\"/>", "<style select=\"candidate comment\" color=\"#ff222222\"/>"))
        assertEquals(argb(0xFF222222), own.plain.commentColor)
        assertEquals(argb(0xFF222222), own.first.commentColor, "the first's comment too")
        // selected: a :selected candidate's colour its parts' too, else the active colour
        val chosen = look(theme("<style select=\"candidate:selected\" color=\"#ff333333\"/>"))
        assertEquals(List(3) { argb(0xFF333333) }, listOf(chosen.selected.color, chosen.selected.labelColor, chosen.selected.commentColor))
    }

    @Test
    fun theBarsBaseIsAColourOrThePicture() {
        assertNull(look(theme("<style select=\"bar\" fill=\"transparent\"/>")).base)
        val pictured = ThemeText.materialLightSource.replace("</colors>", "</colors>\n<picture src=\"p.jpg\" brightness=\"70%\" blur=\"3dp\"><cut orientation=\"portrait\" file=\"p.png\"/></picture>")
        fun withPicture(style: String) = ThemeText.read(pictured.replace("</theme>", "$style\n</theme>"))
        val bar = argb(0xFFE4E7E9)
        assertEquals(BarLook.Base.Picture(3.0, 70.0, null, bar), look(withPicture("<style select=\"bar\" fill=\"picture\"/>")).base, "the theme's")
        assertEquals(
            BarLook.Base.Picture(8.0, 50.0, argb(0x40000000), bar),
            look(withPicture("<style select=\"bar\" fill=\"picture(8dp, 50%, #40000000)\"/>")).base,
        )
        // a gradient: not drawn
        assertNull(look(theme("<style select=\"bar\" fill=\"linear(90deg, @key 0%, @bar 100%)\"/>")).base)
    }

    @Test
    fun scenesSelectAsElsewhere() {
        val t = theme("<style select=\"@dark candidate\" fill=\"#ff000000\"/>", "<style select=\"@landscape candidate\" gap=\"2dp\"/>")
        assertNull(look(t).plain.fill)
        assertEquals(argb(0xFF000000), look(t, setOf("dark")).plain.fill)
        assertEquals(2.0, look(t, setOf("landscape")).gapDp)
    }

    @Test
    fun whatStandsBeforeTheWords() {
        assertEquals(listOf("", "4", "•"), BarLook.LabelStyle.entries.map { it.of(3) })
    }

    // T6b: the bar's height, the code being typed, the toolbar's buttons
    @Test
    fun noneSetIsTheCodeAndToolbarAsBefore() {
        val l = look()
        assertEquals(100.0, l.heightPercent)
        assertEquals(PreeditLook(text, text, null), l.preedit, "the keys' text colour, the underline fcitx's own")
        assertEquals(ToolbarLook(null, null, argb(0xFF7A858A), press, null, argb(0xFF5CB5AB)), l.toolbar, "toolbarIcon, lit in accentKey")
    }

    @Test
    fun theCodeAndToolbarAreTheThemes() {
        val l = look(
            theme(
                "<style select=\"bar\" height=\"120%\"/>",
                "<style select=\"@landscape bar\" height=\"90%\"/>",
                "<style select=\"preedit\" color=\"#ff112233\" underline=\"2dp @accentKey\"/>",
                "<style select=\"toolbar\" fill=\"#ffeeeeee\" radius=\"8dp\" icon-color=\"#ff445566\"/>",
                "<style select=\"toolbar:pressed\" overlay=\"#33000000\"/>",
                "<style select=\"toolbar:selected\" fill=\"@accentKey\" icon-color=\"#ffffffff\"/>",
            ),
        )
        assertEquals(120.0, l.heightPercent)
        assertEquals(PreeditLook(argb(0xFF112233), argb(0xFF112233), PreeditLook.Underline(2.0, argb(0xFF5CB5AB))), l.preedit, "the cursor the text's")
        assertEquals(ToolbarLook(argb(0xFFEEEEEE), Radius(List(4) { 8.0 }), argb(0xFF445566), argb(0x33000000), argb(0xFF5CB5AB), argb(0xFFFFFFFF)), l.toolbar)
        val turned = look(theme("<style select=\"bar\" height=\"120%\"/>", "<style select=\"@landscape bar\" height=\"90%\"/>"), setOf("landscape"))
        assertEquals(90.0, turned.heightPercent)
        // a cursor of its own; no underline at all
        val p = look(theme("<style select=\"preedit\" cursor-color=\"#ffff0000\" underline=\"none\"/>")).preedit
        assertEquals(PreeditLook(text, argb(0xFFFF0000), PreeditLook.Underline(0.0, null)), p)
        // 0 wide is none too, not a hairline
        assertEquals(PreeditLook.Underline(0.0, null), look(theme("<style select=\"preedit\" underline=\"0 @keyText\"/>")).preedit.underline)
        // on, a fill unset: the button's own
        assertEquals(argb(0xFFEEEEEE), look(theme("<style select=\"toolbar\" fill=\"#ffeeeeee\"/>")).toolbar.onFill)
    }

    @Test
    fun eachButtonsIconHasItsOwnSizeOverTheBars() {
        val t = theme(
            "<style select=\"toolbar\" height=\"120%\"/>",
            "<style select=\"toolbar/emoji, toolbar/toolbar-expand\" height=\"140%\"/>",
            "<style select=\"toolbar/key-sound-off\" height=\"80%\"/>",
            "<style select=\"toolbar/lock\" height=\"90%\"/>",
            "<style select=\"toolbar/lock-open\" height=\"100%\"/>",
            "<style select=\"@landscape toolbar/emoji\" height=\"85%\"/>",
        )
        val s = look(t).toolbar.sizes
        assertEquals(120.0, s.all)
        val plain = listOf("emoji" to 140.0, "toolbar-expand" to 140.0, "key-sound-off" to 80.0, "lock" to 90.0, "lock-open" to 100.0)
            .map { (n, p) -> ToolIconRule(n, "", p) }
        assertEquals(plain, s.rules)
        // the winning one last; what a button takes of them is the engine's to say (RustBarTest)
        assertEquals(plain + ToolIconRule("emoji", "landscape", 85.0), look(t, setOf("landscape")).toolbar.sizes.rules)
        assertEquals(emptyList(), look(theme("<style select=\"toolbar/shift\" height=\"120%\"/>")).toolbar.sizes.rules)
    }
}
