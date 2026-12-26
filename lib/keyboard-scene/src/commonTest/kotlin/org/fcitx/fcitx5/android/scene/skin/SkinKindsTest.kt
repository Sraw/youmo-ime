/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.skin

import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.convert
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.face
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.gradient
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.img
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.read
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.sogou
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.text
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Skins without keys' places, and skins a folder down in what holds them. */
class SkinKindsTest {
    private fun SkinConversion.style(sel: String) = themeXml.lines().filter { "select=\"$sel\"" in it }.joinToString("")
    private fun SkinConversion.attr(sel: String, name: String) = Regex(" $name=\"([^\"]*)\"").find(style(sel))?.groupValues?.get(1)
    private fun reason(files: Map<String, ByteArray>) = assertFailsWith<SkinError> { convert(files) }.reason

    private fun diy(keys: String = "", more: Map<String, ByteArray> = emptyMap()) = linkedMapOf(
        "phoneTheme.ini" to text("[General]\nskin_type=2\nskin_name=Mine\nskin_author=Di\npreview_square=square.png\n"),
        "square.png" to img(gradient(300, 200, 0xFFFF9900.toInt(), 0xFFFFCC66.toInt())),
        "640/skin.ini" to text("[Key26_Normal]\nkey_name=gone.png\n"),
        "1080/bg.png" to img(gradient(750, 564, 0xFF203040.toInt(), 0xFF405060.toInt())),
        "1080/key.png" to img(face(123, 168, 9, 0xFF808890.toInt())),
        "1080/press.png" to img(face(123, 168, 9, 0xFFAA5500.toInt())),
        "1080/none.png" to img(Pixels(11, 11)),
        "1080/skin.ini" to text(
            "[KeyboardBg]\nstyle=0\npic=bg.png\n[CandidateBar]\ntextfirst_color=0xffffcc00\ntext_color=0xffffffff\n[PinYin]\ntext_color=0xffeeeeee\n" +
                "[Key26_Normal]\nkey_name=key.png\nlayout_vertical=0,41,47\nlayout_horizontal=0,26,28\ntext_color=0xffffffff\n" +
                "[Key26_Press]\nkey_name=press.png\nlayout_vertical=0,41,47\nlayout_horizontal=0,26,28\ntext_color=0xff000000\n" +
                "[Key26Function_Normal]\nkey_name=none.png\ntext_color=0xffffffff\n[KeyPress_Physics]\nimg_name_0=none.png\n" + keys,
        ),
    ).also { it.putAll(more) }

    // @Uat("ST-730")
    @Test
    fun aSkinOfSogousOwnMaker() {
        val c = convert(diy()).also { read(it) }
        assertEquals("Mine", c.name)
        assertNotNull(c.attr("key", "fill"))
        assertNotNull(c.attr("key:pressed", "fill"))
        // a face all transparent: the picture shows through
        assertEquals("#00000000", c.attr("key.function", "fill"))
        assertTrue(c.layouts.isEmpty())
        assertEquals(setOf(SkinNote.ANIMATION), c.notes.keys - SkinNote.NO_DARK)
    }

    @Test
    fun aKeysOwnPictureInAMadeSkin() {
        val glyph = img(Pixels(123, 168).also { it.paste(Pixels.filled(40, 40, -1), 40, 60) })
        val letters = ('A'..'Z').joinToString("") { "[Key26_$it]\nfore_char_name=g.png\n" }
        val c = convert(
            diy(
                "[Key26Function_del]\nkey_name=key.png\nfore_name=g.png\n[Key26Function_return]\nkey_name=key.png\nfore_name=none.png\ntitle_name_hide=1\n$letters",
                mapOf("1080/g.png" to glyph),
            ),
        ).also { read(it) }
        assertNotNull(c.attr("qwerty/a", "sticker"))
        assertTrue("name=\"backspace\"" in c.themeXml)
        assertTrue("name=\"enter\"" !in c.themeXml)
    }

    @Test
    fun aMadeSkinWithoutKeysIsNone() {
        val files = diy()
        assertEquals(SkinError.Reason.NO_KEYBOARD, reason(files + ("1080/skin.ini" to text("[KeyboardBg]\npic=bg.png\n"))))
        // edges past the picture's: none kept, the whole of it stretched
        read(convert(files + ("1080/skin.ini" to text("[Key26_Normal]\nkey_name=key.png\nlayout_vertical=0,2147483647,2147483647\nlayout_horizontal=0,-1,900\n"))))
    }

    private fun wallpaper(color: String) = mapOf(
        "phoneTheme.ini" to text("[General]\nskin_name=Wall\ntheme_type=phone_wallpaper\n"),
        "1080/w.png" to img(gradient(1080, 760, 0xFF667788.toInt(), 0xFF8899AA.toInt())),
        "1080/phoneSkin.ini" to text("[WALLPAPER]\nKEYSTYLE=2\nBG_IMAGE=w.png\n[TextStyle_Candidate]\nTEXT_COLOR=$color\n[TextStyle_Popup_Qwerty]\nTEXT_COLOR=$color\n"),
    )

    @Test
    fun aWallpaperAloneHasNoKeysDrawn() {
        val dark = convert(wallpaper("0xff000000")).also { read(it) }
        assertEquals("#00000000", dark.attr("key", "fill"))
        assertEquals("#00000000", dark.attr("key.function", "fill"))
        assertEquals("#59ffffff", dark.attr("key:pressed", "fill")?.lowercase())
        assertEquals("#59000000", convert(wallpaper("0xffffffff")).attr("key:pressed", "fill")?.lowercase())
        // without its picture there is no keyboard to show
        assertEquals(SkinError.Reason.NO_KEYBOARD, reason(wallpaper("0xff000000") - "1080/w.png"))
    }

    @Test
    fun qqsSkinIsSogousWithoutItsTheme() {
        val c = SkinConverter.convert(sogou() - "phoneTheme.ini" - "time.ini", SkinFixtures.Platform(), "Bear.qisx")
        assertEquals("Bear", c.name)
    }

    private val trime = text(TrimeFixtures.base)

    // @Uat("ST-731")
    @Test
    fun aSkinAFolderDownInARepository() {
        assertEquals("", SkinConverter.folder(setOf("a.trime.yaml", "x/b.trime.yaml")))
        assertEquals("rime/", SkinConverter.folder(setOf("README.md", "docs/a.yaml", "rime/a.trime.yaml", "z/old/a.trime.yaml")))
        assertNull(SkinConverter.folder(setOf("pnpm-lock.yaml", "src/a.json")))
        assertNull(SkinConverter.folder(setOf("a/b/c/d/e/a.trime.yaml")))
        assertEquals("Base", convert(mapOf("README.md" to text("#"), "rime/base.trime.yaml" to trime)).name)
        val floris = mapOf(
            "extension.json" to text("""{"meta":{"title":"F","maintainers":["A"]},"themes":[{"id":"a","label":"F"}]}"""),
            "stylesheets/a.json" to text("""{"window":{"background":"#ffffff"},"key":{"background":"#eeeeee","foreground":"#111111"}}"""),
        )
        // a lock file at the top is no Trime theme before one that surely is one's
        assertEquals("F", convert(floris.mapKeys { "theme/src/${it.key}" } + ("pnpm-lock.yaml" to text("lockfileVersion: 9"))).name)
    }

    @Test
    fun anIflytekSkinMadeFromItsTemplate() {
        val files = mutableMapOf(
            "info.ini" to text("[THEME_INFO]\nNAME=Tea\nAUTHOR=Ef\nPreview_Image=p.png\n"),
            "p.png" to img(gradient(300, 200, 0xFFFF9900.toInt(), 0xFFFFCC66.toInt())),
            "font.ttf" to text("font"),
            "1080/res/bg.png" to img(gradient(1080, 900, 0xFFEEDDCC.toInt(), 0xFFCCBBAA.toInt())),
            "1080/res/key.png" to img(face(90, 144, 6, 0xFFFFFFFF.toInt())),
            "1080/res/press.png" to img(face(90, 144, 6, 0xFFAA5500.toInt())),
            "1080/res/fn.png" to img(face(153, 160, 6, 0xFFDDCCAA.toInt())),
            "1080/res/del.png" to img(Pixels(153, 160).also { it.paste(Pixels.filled(50, 30, 0xFF6A3427.toInt()), 50, 65) }),
            "1080/image.ini" to text(
                "[Image26]\nSRC=bg.png\n[Image3]\nSRC=fn.png\nScale=40,40,113,120\n[Image606]\nSRC=key.png\nScale=30,30,60,114\n" +
                    "[Image8606]\nSRC=press.png\nScale=30,30,60,1140\n[Image11150]\nSRC=del.png\n",
            ),
            "1080/style.ini" to text(
                "[601]\nNM_Image=3\n[602]\nNM_Color=FF6a3427\nPS_Color=FFffffff\n[606]\nNM_Color=FF6a3427\nFont=font.ttf\n[614]\nNM_Color=FF6a3427\nFS_Color=FF522014\n" +
                    "[1125,604]\nNM_Image=606\nPS_Image=8606\n[1112,604]\nNM_Image=606\n",
            ),
        )
        val c = convert(files).also { read(it) }
        assertEquals("Tea", c.name)
        assertTrue(listOf("key", "key.function", "key.space").all { c.attr(it, "fill") != null })
        assertTrue("name=\"backspace\"" in c.themeXml)
        assertContentEquals(text("font"), c.files.filterIsInstance<SkinOutput.Bytes>().first { it.name.endsWith(".ttf") }.bytes)
        assertEquals(SkinError.Reason.NO_KEYBOARD, reason(files + ("1080/style.ini" to text("[606]\nNM_Color=FF6a3427\n"))))
    }
}
