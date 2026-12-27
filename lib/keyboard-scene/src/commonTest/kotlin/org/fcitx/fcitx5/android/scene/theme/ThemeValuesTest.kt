/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

import org.fcitx.fcitx5.android.scene.layout.PackLayouts
import org.fcitx.fcitx5.android.scene.pet.PetLimits
import org.fcitx.fcitx5.android.scene.pet.PetState
import org.fcitx.fcitx5.android.scene.theme.SoundFile.Format
import org.fcitx.fcitx5.android.scene.theme.SoundFile.Info
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What the values the Rust engine reads a pack into say of themselves. */
class ThemeValuesTest {
    @Test
    fun appVersionsCompared() {
        assertTrue(Meta.newer("0.6.0", "0.5.2"))
        assertTrue(Meta.newer("0.6.1", "v0.6.0-12-gabcdef"))
        assertTrue(!Meta.newer("0.6.0", "0.6.0-12-gabcdef"))
        assertTrue(!Meta.newer("0.6.0", "0.6"), "no patch: cannot tell")
        assertTrue(!Meta.newer("0.6.0", "dev"), "garbage: cannot tell")
        assertTrue(!Meta.newer("0.6.0", ""))
        assertTrue(!Meta.newer("1.0.0", "0.6.0.1"))
        assertTrue(Meta.newer("0.10.0", "0.9.9"), "numbers, not text")
        assertTrue(!Meta.newer("0.6.0", "0.6.0-beta1"), "a beta of the version is not older")
    }

    @Test
    fun colourFunctions() {
        val white = Argb.of(255, 255, 255, 255)
        val vars = mapOf("w" to white, "k" to Argb.of(255, 0, 0, 0), "g" to Argb.of(255, 100, 100, 100))
        fun c(name: String, percent: Double, vararg of: String) = ColorExpr.Fn(name, of.map(ColorExpr::Ref), percent).resolve(vars::get)
        assertEquals(Argb.of(255, 50, 50, 50), c("darker", 50.0, "g"))
        assertEquals(Argb.of(255, 178, 178, 178), c("lighter", 50.0, "g"))
        assertEquals(Argb.of(128, 255, 255, 255), c("alpha", 50.0, "w"), "alpha sets, not multiplies")
        assertEquals(Argb.of(255, 26, 26, 26), c("mix", 10.0, "k", "w"))
        assertNull(c("darker", 10.0, "missing"))
        val primary = ColorExpr.System("primary", ColorExpr.Literal(white))
        assertEquals(white, primary.resolve({ null }), "none given: the fallback")
        assertEquals(vars["g"], primary.resolve({ null }, { vars["g"] }))
        assertEquals("#80ffffff", Argb.of(128, 255, 255, 255).toString())
    }

    @Test
    fun aThemesSoundsAreFewAndSmallTogether() {
        val second = Info(Format.WAV, 2, 48_000, 1000)
        assertEquals(192_000, second.decoded)
        assertNull(SoundFile.over(List(43) { second }))
        assertEquals(SoundFile.Over.DECODED, SoundFile.over(List(44) { second }))
        val click = Info(Format.OGG, 1, 8000, 10)
        assertNull(SoundFile.over(List(SoundFile.MAX_FILES) { click }))
        assertEquals(SoundFile.Over.FILES, SoundFile.over(List(SoundFile.MAX_FILES + 1) { click }))
    }

    @Test
    fun aPacksLayoutsHaveIdsOfTheirOwn() {
        assertTrue(Regex("t[0-9a-f]{8}-qwerty").matches(PackLayouts.idOf("字", "qwerty")))
        // FNV-1a's own test values
        assertEquals("t811c9dc5-nine", PackLayouts.idOf("", "nine"))
        assertEquals("te40c292c-nine", PackLayouts.idOf("a", "nine"))
        assertEquals(listOf(true, true, false, false), listOf("stroke", "grouped-bottom", "qwerty", "mine").map(PackLayouts::replaces))
        val old = """shortcut="full/d" shortcut='full/u' label="full/x""""
        assertEquals("""shortcut="luan17/d" shortcut='luan17/u' label="full/x"""", PackLayouts.aliased("luan17", old))
        assertEquals(old, PackLayouts.aliased("k14", old))
    }

    @Test
    fun aRasterIsNamedByItsSuffix() {
        assertEquals(listOf(true, true, false, false), listOf("a.png", "B.WEBP", "a.svg", "png").map(RasterIcon::named))
    }

    @Test
    fun aSheetIsOfWholeFramesWithinTheLimits() {
        val state = PetState("a.png", frames = 8, columns = 4, fps = 8, loop = true)
        assertNull(PetLimits.check(state, 400, 200, 1000))
        val refused = listOf(
            PetLimits.check(state, 400, 200, 1000, animated = true) to "an animated WebP: a sheet is a still image",
            PetLimits.check(state, 400, 200, 513L * 1024) to "513 KB, over 512 KB",
            PetLimits.check(state, 0, 200, 1000) to "not an image",
            PetLimits.check(state, 2052, 200, 1000) to "2052×200 px, over 2048 px a side",
            PetLimits.check(state, 401, 200, 1000) to "401 px wide, not 4 columns",
            PetLimits.check(state, 400, 201, 1000) to "201 px high, not 2 rows",
            PetLimits.check(state, 1200, 200, 1000) to "frames of 300×100 px, over 256 px a side",
        )
        for ((said, want) in refused) assertEquals(want, said)
    }
}
