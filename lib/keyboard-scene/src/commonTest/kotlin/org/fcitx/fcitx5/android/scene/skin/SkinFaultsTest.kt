/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.skin

import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.baidu
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.convert
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.face
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.img
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.read
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.sogou
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.text
import org.fcitx.fcitx5.android.scene.skin.XunfeiFixtures.store
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Skins that say what no theme can hold, or name what they have not: converted all the same, and said. */
class SkinFaultsTest {
    private fun trime(style: String, vararg more: Pair<String, ByteArray>) = convert(
        linkedMapOf(
            "a.trime.yaml" to text(
                "name: A\nstyle:\n  color_scheme: a\n$style\npreset_color_schemes:\n  a:\n    name: A\n    back_color: 0xEEEEEE\n" +
                    "    text_color: 0x333333\n    key_back_color: 0xFFFFFF\n    key_text_color: 0x112233\n",
            ),
            *more,
        ),
    )

    private fun floris(shape: String) = convert(
        linkedMapOf(
            "extension.json" to text("""{"meta":{"title":"F","maintainers":["A"]},"themes":[{"id":"a","label":"F"}]}"""),
            "stylesheets/a.json" to text("""{"window":{"background":"#ffffff"},"key":{"background":"#eeeeee","foreground":"#111111","shape":"$shape"}}"""),
        ),
    )

    private fun SkinConversion.keyRadius() = themeXml.lines().first { "select=\"key\"" in it && "radius=" in it }.substringAfter("radius=\"").substringBefore('"')

    // @Uat("ST-733")
    @Test
    fun cornersPastWhatAThemeMayHaveAreItsMostOrACapsule() {
        assertEquals("5dp", trime("  round_corner: 5").keyRadius())
        assertEquals("24dp", trime("  round_corner: 25").also { read(it) }.keyRadius())
        assertEquals("50%", trime("  round_corner: 50").also { read(it) }.keyRadius())
        assertEquals("50%", floris("rounded-corner(32dp, 32dp, 32dp, 32dp)").also { read(it) }.keyRadius())
        assertEquals("50%", floris("rounded-corner(50%, 50%, 50%, 50%)").also { read(it) }.keyRadius())
        val ten = floris("rounded-corner(10%, 10%, 10%, 10%)").also { read(it) }.keyRadius().removeSuffix("dp").toDouble()
        assertEquals(BaiduNames.ROW_DP / 10, ten, 0.1)
    }

    // a colour named by another, twelve times over: one more is none
    @Test
    fun aColourIsFollowedThroughTwelveNames() {
        fun named(hops: Int) = convert(
            linkedMapOf(
                "a.trime.yaml" to text(
                    "name: A\nstyle:\n  color_scheme: a\npreset_color_schemes:\n  a:\n    name: A\n    back_color: 0xEEEEEE\n" +
                        "    key_back_color: 0xFFFFFF\n    key_text_color: c1\n" +
                        (1 until hops).joinToString("") { "    c$it: c${it + 1}\n" } + "    c$hops: 0x0A5511\n",
                ),
            ),
        ).themeXml
        assertContains(named(12), "#0a5511")
        assertFalse("#0a5511" in named(13))
    }

    @Test
    fun aNumberThatIsNoneIsNotRounded() {
        for (v in listOf("NaN", "Infinity", "-Infinity", "1e999")) {
            read(trime("  round_corner: $v\n  horizontal_gap: $v\n  vertical_gap: $v"))
        }
    }

    @Test
    fun theFirstFontOfAListThatIsThere() {
        val listed = trime("  key_font: [gone.ttf, here.ttf, more.ttf]", "fonts/here.ttf" to text("here"), "fonts/more.ttf" to text("more"))
        assertContains(listed.themeXml, """src="skin-here.ttf"""")
        assertTrue(SkinNote.FONT !in listed.notes)
        val none = trime("  key_font: [gone.ttf, lost.ttf]")
        assertTrue("<font" !in none.themeXml && SkinNote.FONT in none.notes)
    }

    @Test
    fun aFontTheSystemDoesNotOpenIsLeftOutAndTheRestStays() {
        val base = SkinFixtures.Platform()
        val c = SkinConverter.convert(sogou(), object : SkinPlatform by base { override fun fontReads(bytes: ByteArray) = false }, "file")
        assertTrue("font" !in read(c).toString().lowercase() || "<font" !in c.themeXml)
        assertTrue("font=" !in c.themeXml && c.files.none { it.name.endsWith(".ttf") })
        assertTrue(SkinNote.FONT in c.notes)
        assertContains(SkinConverter.convert(sogou(), base, "file").themeXml, "<font")
    }

    @Test
    fun aPictureNamedAndNotThereIsSaid() {
        assertTrue(SkinNote.IMAGES !in convert(sogou()).notes)
        assertTrue(SkinNote.IMAGES in convert(sogou().also { it -= "1080/status1/enter.png" }).notes)
        assertTrue(SkinNote.IMAGES !in convert(SkinFixtures.baidu()).notes)
        assertTrue(SkinNote.IMAGES in convert(SkinFixtures.baidu().also { it -= "res/panel.png" }).notes)
    }

    @Test
    fun aPictureNamedInAnotherCaseIsFound() {
        val files = sogou()
        files["1080/status1/ENTER.PNG"] = files.remove("1080/status1/enter.png")!!
        val c = convert(files)
        assertTrue(SkinNote.IMAGES !in c.notes)
        assertEquals(convert(sogou()).themeXml, c.themeXml)
    }

    // whatever case the archive has them in, the same theme
    private fun shouted(files: Map<String, ByteArray>, vararg names: String): SkinConversion {
        val inCaps = files.mapKeys { (n, _) -> n.substringAfterLast('/').let { leaf -> if (leaf in names) n.removeSuffix(leaf) + leaf.uppercase() else n } }
        assertEquals(names.size, (inCaps.keys - files.keys).size)
        return convert(inCaps)
    }

    @Test
    fun aBoardAPictureOrASoundInCapitalsIsFound() {
        assertEquals(convert(baidu()).themeXml, shouted(baidu(), "py_26.ini").themeXml)
        val own = store(sizes = listOf(720))
        assertEquals(convert(own).themeXml, shouted(own, "key.png").themeXml)
        val sounds = shouted(sogou(), "tick.wav")
        assertContains(sounds.themeXml, "<sound ")
        assertEquals(convert(sogou()).themeXml, sounds.themeXml)
    }

    @Test
    fun aNightOverMidnightIsTheNight() {
        val files = sogou(periods = 3)
        files["time.ini"] = text(
            "[1080]\nSTATUS_LIST=status1,status2,status3\n[status1]\nSTART=5\nEND=17\n[status2]\nSTART=17\nEND=19\n[status3]\nSTART=19\nEND=5\n",
        )
        files["1080/status3/bg.png"] = img(Pixels.filled(1080, 700, 0xFF0000FF.toInt()))
        val dark = (convert(files).files.first { it.name == "board-dark.png" } as SkinOutput.Image).pixels
        assertEquals(0xFF0000FF.toInt(), dark[dark.width / 2, dark.height - 5])
    }

    // every key its own face section of one picture: drawn and written once, not once a section
    private fun manyFaces(): MutableMap<String, ByteArray> {
        val files = sogou(periods = 1)
        val r = "1080/status1/"
        val more = ('A'..'Z').joinToString("") { "[Key_$it]\nBG_IMAGES=Own_$it\n[Own_$it]\nNORMAL=same.png,20,86,20,136\nPRESSED=same_p.png,20,86,20,136\n" }
        files[r + "same.png"] = img(face(106, 156, 4, 0xFF123456.toInt()))
        files[r + "same_p.png"] = img(face(106, 156, 4, 0xFF654321.toInt()))
        files[r + "phoneSkin.ini"] = files.getValue(r + "phoneSkin.ini") + text(more)
        return files
    }

    @Test
    fun onePictureOfManyKeysIsOneFile() {
        val c = convert(manyFaces())
        val same = c.files.filterIsInstance<SkinOutput.Image>().count { o -> o.pixels[o.pixels.width / 2, o.pixels.height / 2] == 0xFF123456.toInt() }
        assertEquals(1, same)
        assertTrue(c.files.size < 26)
    }

    @Test
    fun nothingMoreIsDrawnOnceTheImportIsToEnd() {
        val base = SkinFixtures.Platform()
        var asked = 0
        val c = SkinConverter.convert(manyFaces(), object : SkinPlatform by base { override fun stopped() = ++asked > 1 }, "file")
        assertTrue(asked > 2)
        assertEquals(1, c.files.filterIsInstance<SkinOutput.Image>().count { it.name.startsWith("l-") }, c.files.map { it.name }.toString())
    }

    @Test
    fun aNameNoOneCouldSeeIsNone() {
        assertEquals("", SkinTheme.themeName("\u200B\u2060\uFEFF"))
        assertEquals("ab", SkinTheme.themeName("a\u0085b\u009F"))
        assertEquals("a\u200Db", SkinTheme.themeName("a\u200Db"))
        assertEquals("my skin", convert(sogou(name = "\u200B"), fallback = "my skin").name)
        assertNull(SkinText.number("NaN"))
    }
}
