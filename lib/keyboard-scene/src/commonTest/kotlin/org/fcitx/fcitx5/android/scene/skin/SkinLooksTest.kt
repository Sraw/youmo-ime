/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.skin

import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.convert
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.convertWith
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.face
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.img
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.read
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.sogou
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.source
import org.fcitx.fcitx5.android.scene.skin.SkinFixtures.text
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** What a skin draws where its own app draws it, and at its size. */
class SkinLooksTest {
    private fun SkinConversion.style(sel: String) = themeXml.lines().filter { "select=\"$sel\"" in it }.joinToString("")
    private fun SkinConversion.attr(sel: String, name: String) = Regex(" $name=\"([^\"]*)\"").find(style(sel))?.groupValues?.get(1)
    private fun SkinConversion.picture(name: String?) = files.filterIsInstance<SkinOutput.Image>().first { it.name == name }.pixels

    // classic Baidu: keys 100 × 150, each letter a picture 20 × 30 of its own, 中/英, comma and period with their own faces
    private fun baidu(first: String = "") = convert(
        buildMap {
            val atlas = Pixels(26 * 20, 30)
            for (i in 0 until 26) atlas.paste(Pixels.filled(20, 30, (0xFF101010.toInt()) + i * 0x040201), i * 20, 0)
            put("res/abc.png", img(atlas))
            put("res/abc.til", text((1..26).joinToString("") { "[IMG$it]\nSOURCE_RECT=${(it - 1) * 20},0,20,30\n" }))
            put("res/over.png", img(Pixels.filled(540, 300, 0xFF00FF00.toInt())))
            put("res/over.til", text("[IMG1]\nSOURCE_RECT=0,0,540,300\n"))
            put(
                "port/res/default.css",
                text(
                    (1..26).joinToString("") { "[STYLE$it]\nNM_IMG=abc,$it\n" } + "[STYLE50]\nNM_COLOR=ffffff\n[STYLE51]\nNM_COLOR=8899aa\n" +
                        "[STYLE52]\nNM_COLOR=ff0000\n[STYLE53]\nNM_COLOR=00ff00\n[STYLE54]\nNM_COLOR=0000ff\n[STYLE55]\nNM_COLOR=222222\n[STYLE60]\nNM_IMG=over,1\n",
                ),
            )
            put("port/gen.ini", text("[PANEL]\nSIZE=1080,600\nBACK_STYLE=50\n[CAND]\nVIEW_RECT=0,0,1080,126\n[OFFSET3]\nPOS=0,20\n"))
            put(
                "port/py_26.ini",
                text(
                    first + ('a'..'z').mapIndexed { i, c ->
                        "[KEY${i + 1}]\nVIEW_RECT=${i % 10 * 100},${i / 10 * 150},100,150\nBACK_STYLE=50\nFORE_STYLE=${i + 1}\nPOS_TYPE=3\nCENTER=$c\n"
                    }.joinToString("") + listOf("F12" to 51, "F16" to 52, "，" to 53, "。" to 54, "F36" to 51).mapIndexed { i, (c, s) ->
                        "[KEY${i + 40}]\nVIEW_RECT=${i * 100},450,100,150\nBACK_STYLE=$s\nFORE_STYLE=55\nCENTER=$c\n"
                    }.joinToString(""),
                ),
            )
        },
    )

    // @Uat("ST-732")
    @Test
    fun aLetterDrawnAsAPictureKeepsItsSizeAndPlaceOnTheKey() {
        val c = baidu().also { read(it) }
        val p = c.picture(c.attr("qwerty/a", "sticker"))
        assertEquals(100 to 150, p.width to p.height)
        assertEquals(Pixels.Box(40, 80, 60, 110), p.opaqueBounds())
    }

    @Test
    fun theLanguageKeyAndTheMarksHaveTheirOwnFaces() {
        val c = baidu()
        assertEquals("#ff0000", c.attr("key[role=lang]", "fill"))
        assertEquals("#00ff00", c.attr("key[role=comma]", "fill"))
        assertEquals("#0000ff", c.attr("key[role=period]", "fill"))
        // the same as the function keys: theirs
        assertEquals("", c.style("key[role=backspace]"))
    }

    @Test
    fun aPictureLaidOverThePanelIsTheBoards() {
        val c = baidu(first = "[KEY0]\nVIEW_RECT=0,0,1080,600\nBACK_STYLE=60\n")
        assertFalse(SkinNote.DECORATION in c.notes)
        val board = c.files.filterIsInstance<SkinOutput.Image>().map { it.pixels }.maxBy { it.width * it.height }
        assertEquals(0xFF00FF00.toInt(), board.argb.last())
        // one over a corner of it is still a decoration, not carried over
        assertTrue(SkinNote.DECORATION in baidu(first = "[KEY0]\nVIEW_RECT=0,0,300,300\nBACK_STYLE=60\n").notes)
    }

    @Test
    fun sogousKeysOfTheirOwn() {
        val files = sogou(periods = 1)
        val ini = files.keys.single { it.endsWith("phoneSkin.ini") }
        val r = ini.removeSuffix("phoneSkin.ini")
        val colors = listOf("Lang", "Sym", "Num", "Comma", "Two", "Clear")
        colors.forEachIndexed { i, n -> files["$r$n.png"] = img(face(106, 156, 4, 0xFF000000.toInt() or (0x303030 + 0x10 * i))) }
        val more = listOf("Key_SwitchToEN_Qwerty", "Key_SymbolTable_Qwerty", "Key_Symbols_Qwerty", "Key_UDSymbol1_Qwerty", "Key_ABC", "Key_Clear_Input")
            .zip(colors).joinToString("") { (key, n) -> "[KeyBg_$n]\nNORMAL=$n.png,20,86,20,136\n[$key]\nBG_IMAGES=KeyBg_$n\n" }
        val c = convert(files + (ini to files.getValue(ini) + text(more))).also { read(it) }
        for (sel in listOf("key[role=lang]", "key[role=symbols]", "key[role=numbers]", "key[role=comma]", "nine/2", "nine/reset")) {
            assertNotNull(c.attr(sel, "fill"), sel)
        }
        // none named: the app's 中/英 key a function key as in Sogou's own, the marks as the others
        val plain = convert(sogou(periods = 1))
        assertEquals(plain.attr("key.function", "fill"), plain.attr("key[role=lang]", "fill"))
        assertEquals("", plain.style("key[role=comma]") + plain.style("nine/2"))
    }

    @Test
    fun anIconInTheMiddleOfAKeySizedPictureIsDrawnAtItsSize() {
        val key = Pixels(360, 150).also { it.paste(Pixels.filled(36, 36, 0xFF112233.toInt()), 162, 57) }
        val c = SkinIcons.close(SkinIcon(key, key), 72)
        assertEquals(72 to 72, c.normal.width to c.normal.height)
        assertEquals(Pixels.Box(18, 18, 54, 54), c.normal.opaqueBounds())
        assertEquals(72, c.pressed?.width)
        // one that fills its picture as it is
        assertEquals(40, SkinIcons.close(SkinIcon(Pixels.filled(40, 40, -1), null), 72).normal.width)
    }

    @Test
    fun aWordOfItsGroundsColourIsMadeOneToRead() {
        val look = SkinLook(1080).apply {
            boardColor = 0xFFEEEEEE.toInt()
            keys["key"] = SkinKey(SkinFill.Color(0xFFFFFFFF.toInt()), null, 0xFF222222.toInt(), null, false)
            keys["key.function"] = SkinKey(SkinFill.Color(0xFFDDDDDD.toInt()), null, 0xFFE0E0E0.toInt(), null, true)
            keys["key.space"] = SkinKey(SkinFill.Color(0xFF202020.toInt()), null, 0xFF222222.toInt(), null, true)
            keys["key[role=shift]"] = SkinKey(SkinFill.Color(0xFFDDDDDD.toInt()), null, 0xFF666666.toInt(), null, true)
            first = 0xFFEDEDED.toInt()
            candidate = 0xFF333333.toInt()
        }
        convertWith(source(look))
        assertEquals(0xFF222222.toInt(), look.keys.getValue("key.function").color)
        assertEquals(0xFFFFFFFF.toInt(), look.keys.getValue("key.space").color)
        assertEquals(0xFF666666.toInt(), look.keys.getValue("key[role=shift]").color)
        assertEquals(0xFF333333.toInt(), look.first)
    }

    @Test
    fun aWordReadOnItsFaceKeepsItsColour() {
        // the black board shows through the face's margins, which are cut off
        val files = XunfeiFixtures.store(sizes = listOf(720)) { it.getValue("Style_Keyboard_Key_Fore_2")[0] = "TEXT_COLOR=0xFF555555" }
        val res = XunfeiFixtures.TOP + "720/res/"
        files[res + "board.png"] = img(Pixels.filled(720, 600, 0xFF000000.toInt()))
        files[res + "key.png"] = img(face(99, 144, 24, 0xFFDDDDDD.toInt()))
        val c = convert(files).also { read(it) }
        assertTrue("<color name=\"keyText\" value=\"#555555\"/>" in c.themeXml)
    }

    private val scheme = "preset_color_schemes:\n  a:\n    name: A\n    back_color: 0xEEEEEE\n    text_color: 0x333333\n    key_back_color: 0xFFFFFF\n    key_text_color: 0x112233\n"

    @Test
    fun trimesFirstCandidateKeepsItsGround() {
        val c = convert(mapOf("a.trime.yaml" to text("style:\n  color_scheme: a\n" + scheme + "    hilited_candidate_back_color: 0x004488\n    hilited_candidate_text_color: 0xFFFFFF\n"))).also { read(it) }
        assertEquals("#004488", c.attr("candidate:first", "fill"))
        assertTrue("#ffffff" in c.themeXml.lowercase())
    }

    @Test
    fun aTrimeBoardWithoutBackspaceIsNotTheKeyboard() {
        // the larger file is a variant for a device with keys of its own
        val variant = TrimeFixtures.base.replace("name: Base", "name: Pad").replace("{click: BS, width: 15}", "{click: Tab, width: 15}") + "#".repeat(4000) + "\n"
        val whole = TrimeFixtures.base.replace("name: Base", "name: Phone")
        val both = convert(mapOf("pad.trime.yaml" to text(variant), "phone.trime.yaml" to text(whole)))
        assertEquals("Phone", both.name.substringBefore(" ·"))
        assertTrue(both.layouts.isNotEmpty())
        val alone = convert(mapOf("pad.trime.yaml" to text(variant)))
        assertEquals("Pad", alone.name.substringBefore(" ·"))
        assertTrue(alone.layouts.isEmpty())
    }

    @Test
    fun florisKeysNamedByTheirCode() {
        val c = convert(
            linkedMapOf(
                "extension.json" to text("""{"meta":{"title":"F","maintainers":["A"]},"themes":[{"id":"a","label":"F"}]}"""),
                "stylesheets/a.json" to text(
                    """{"window":{"background":"#ffffff"},"key":{"background":"#eeeeee","foreground":"#111111"},"key[code=-7]":{"background":"#ff0000"},""" +
                        """"key[code=-202]":{"foreground":"#0000ff"},"key[code=-7,-11,-202,-201]":{"background":"#cccccc","foreground":"#222222"}}""",
                ),
            ),
        ).also { read(it) }
        assertEquals("#cccccc", c.attr("key.function", "fill"))
        assertEquals("#ff0000", c.attr("key[role=backspace]", "fill"))
        // what it leaves out is the function keys'
        assertEquals("#cccccc", c.attr("key[role=symbols]", "fill"))
        assertEquals("", c.style("key[role=shift]"))
    }
}
