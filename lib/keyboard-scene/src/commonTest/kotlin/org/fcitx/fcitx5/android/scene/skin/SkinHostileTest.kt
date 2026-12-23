/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.skin

import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.convert
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.read
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.sogou
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.text
import kotlin.math.sqrt
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

// skins made to take the memory, the stack or minutes of whoever imports them; Rust's twins are in tests/hostile_skins.rs
class SkinHostileTest {
    // a picture is its width and height in its bytes, all one colour
    private object Sized : SkinPlatform {
        override fun image(bytes: ByteArray): SkinImage? {
            val (w, h) = bytes.decodeToString().removePrefix("PIC ").split('x').map { it.toIntOrNull() ?: return null }
            return PixelsImage(Pixels(w, h))
        }
        override fun legacyText(bytes: ByteArray) = ""
        override fun layoutSources(): LayoutCheck.Sources? = null
    }

    // a Trime theme of six pictures [w]×[w]
    private fun pictures(w: Int): Map<String, ByteArray> {
        val of = listOf("back", "text_back", "key_back", "hilited_key_back", "off_key_back", "hilited_off_key_back")
        val yaml = "config_version: \"1\"\nname: p\nstyle:\n  color_scheme: a\npreset_color_schemes:\n  a:\n    name: a\n" +
            of.joinToString("") { "    ${it}_color: $it.png\n" } + "preset_keyboards:\n  default:\n    width: 10\n    keys:\n" +
            "qwertyuiopasdfghjklzxcvbnm".map { "      - {click: $it}\n" }.joinToString("")
        return mapOf("p.trime.yaml" to text(yaml)) + of.associate { "backgrounds/$it.png" to text("PIC ${w}x$w") }
    }

    // @Uat("ST-101")
    @Test
    fun picturesPastWhatALookMayHoldAreRefusedAsTooBig() {
        val w = sqrt(SkinLimits.MAX_IMAGE_PIXELS.toDouble()).toInt()
        val e = assertFailsWith<SkinError> { SkinConverter.convert(pictures(w), Sized, "p.trime.yaml") }
        assertEquals(SkinError.Reason.UNPACKED_TOO_BIG, e.reason)
        SkinConverter.convert(pictures(600), Sized, "p.trime.yaml")
    }

    @Test
    fun aNinePatchManyKeysShareIsCutAndCountedOnce() {
        val w = sqrt(SkinLimits.MAX_IMAGE_PIXELS.toDouble()).toInt()
        val files = SkinFiles(listOf("a", "b", "c").associate { "$it.9.png" to text("PIC ${w}x$w") }, Sized)
        val a = assertNotNull(files.nine("a.9.png")).pixels
        assertEquals(w - 2, a.width)
        repeat(20) { assertTrue(a === files.nine("a.9.png")?.pixels) }
        assertNotNull(files.nine("b.9.png"))
        assertTrue(!files.tooBig)
        assertNull(files.nine("c.9.png"))
        assertTrue(files.tooBig)
    }

    private fun levels(v: Any?): Int = when (v) {
        is List<*> -> 1 + (v.maxOfOrNull(::levels) ?: 0)
        is Map<*, *> -> 1 + (v.values.maxOfOrNull(::levels) ?: 0)
        else -> 0
    }

    @Test
    fun aliasesBuiltOnEachOtherGoNoDeeperThanWhatIsWrittenOut() {
        val rows = listOf(
            Triple("a level a line", "k: &a [*a]\n", 90_000),
            Triple("sixty a line", "k: &a ${"[".repeat(60)}*a${"]".repeat(60)}\n", 7_000),
            Triple("on lines of their own", "k: &a\n  - *a\n", 45_000),
            Triple("merged", "k: &a\n  <<: *a\n  m: *a\n", 30_000),
        )
        for ((why, line, n) in rows) {
            assertTrue(levels(SkinYaml.parse(line.repeat(n))) <= SkinYaml.MAX_DEPTH + 1, why)
            // enough of it to pass the depth, for the Rust reader to stop at the same one
            assertTrue(levels(SkinCorpus.yaml(line.repeat(70))) <= SkinYaml.MAX_DEPTH + 1, why)
        }
        assertEquals(4, levels(SkinCorpus.yaml("a: &a [[1]]\nb:\n  c: *a\n")), "one that fits is the value")
    }

    @Test
    fun referencesPutTogetherPastWhatYamlReadsAreRefused() {
        // each composed one at the bottom of the next: fifty-five levels a reference
        fun deep(inner: String) = "{a: ".repeat(55) + inner + "}".repeat(55)
        fun of(n: Int) = "k0: ${deep("1")}\n" + (1..n).joinToString("") { "k$it: ${deep("{__include: '/k${it - 1}'}")}\n" }
        assertTrue(levels(SkinCorpus.compose(of(1), emptyMap()).root) > SkinYaml.MAX_DEPTH)
        val e = assertFailsWith<SkinError> { SkinCorpus.compose(of(25), emptyMap()) }
        assertEquals(SkinError.Reason.BROKEN to "past ${RimeCompose.MAX_LEVELS} levels", e.reason to e.detail)
        val patched = assertFailsWith<SkinError> {
            SkinCorpus.compose("${of(17)}__patch:\n  ${"a/".repeat(60)}b: {__include: '/k17'}\n", emptyMap())
        }
        assertEquals("past ${RimeCompose.MAX_LEVELS} levels", patched.detail)
    }

    @Test
    fun aKeysNameLongerThanAnyRealOneIsNoKeys() {
        assertNotNull(BaiduNames.key("KEY_a_S1_wide"))
        assertNotNull(BaiduNames.key("KEY_a_S1_" + "w".repeat(100)))
        assertNull(BaiduNames.key("KEY_a_S1_" + "w".repeat(200)))
        assertNull(BaiduNames.key("KEY_" + "_".repeat(500_000)))
    }

    @Test
    fun aPeriodListedAgainAndAgainIsOnePeriod() {
        val files = sogou(periods = 2)
        val hours = (1..1000).joinToString(",") { "99" }
        files["time.ini"] = text(
            "[General]\nSUPPORT_SCREEN=1080\n[1080]\nSTATUS_LIST=${"status1,status2,".repeat(500)}\n" +
                "[status1]\nSTART=6,$hours\nEND=18,$hours\n[status2]\nSTART=18,0\nEND=24,6\n",
        )
        val c = convert(files)
        assertTrue(SkinNote.MORE_PERIODS !in c.notes, "${c.notes}")
        assertEquals(setOf(false, true), read(c).variants)
    }

    // each theme of [themes]: its id, its line's other fields, its window's background
    private fun floris(vararg themes: Triple<String, String, String>, more: String = ""): Map<String, ByteArray> =
        mapOf("extension.json" to text("""{"meta":{"title":"F"},"themes":[${themes.joinToString(",") { """{"id":"${it.first}","label":"${it.first}"${it.second}}""" }}]}""")) +
            themes.associate { (id, _, bg) -> "stylesheets/$id.json" to text("""{"window":{"background":"$bg"},"key":{"background":"#808080"$more}}""") }

    private fun of(files: Map<String, ByteArray>) = convert(files).let { read(it).let { t -> t.name to t.variants } to it.notes.keys }

    // @Uat("ST-101")
    @Test
    fun theVersionsOfAThemeOfTwoDarkOnesAreAsItSaysThemselves() {
        val day = Triple("day", ""","isNight":false""", "#202020")
        val night = Triple("night", ""","isNight":true""", "#000000")
        for (files in listOf(floris(day, night), floris(night, day))) {
            assertEquals("day" to setOf(false, true), of(files).first)
        }
        assertEquals("day" to setOf(true), of(floris(day)).first, "one alone is dark as it looks")
        assertEquals("light" to setOf(false, true), of(floris(day, night, Triple("light", "", "#ffffff"))).first, "a light one is there")
    }

    @Test
    fun aThemeListedAgainAndAgainIsLookedAtOnce() {
        val a = Triple("a", "", "#ffffff")
        val b = Triple("b", "", "#000000")
        assertTrue(SkinNote.MORE_THEMES !in of(floris(a, b, a, b, a)).second)
        assertTrue(SkinNote.MORE_THEMES in of(floris(a, b, Triple("c", "", "#ffffff"))).second)
        val many = (1..200).map { Triple("t$it", "", "#ffffff") }.toTypedArray()
        assertTrue(SkinNote.MORE_THEMES in of(floris(*many)).second)
    }

    @Test
    fun aFontNamedAndNotThereIsSaid() {
        val a = Triple("a", "", "#ffffff")
        assertTrue(SkinNote.FONT in of(floris(a, more = ""","font-family":"`Moss`"""")).second)
        assertTrue(SkinNote.FONT !in of(floris(a, more = ""","font-family":"sans-serif"""")).second)
    }
}
