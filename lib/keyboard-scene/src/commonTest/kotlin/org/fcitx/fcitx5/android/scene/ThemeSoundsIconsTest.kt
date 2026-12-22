/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Fixtures.ok
import org.fcitx.fcitx5.android.scene.Fixtures.problems
import org.fcitx.fcitx5.android.scene.Fixtures.warnings
import org.fcitx.fcitx5.android.scene.Fixtures.withStyle
import org.fcitx.fcitx5.android.scene.theme.Selector
import org.fcitx.fcitx5.android.scene.theme.SoundFile
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.fcitx.fcitx5.android.scene.theme.ThemeReader
import org.fcitx.fcitx5.android.scene.theme.ThemeWriter
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 060-theme-sounds-icons, a theme read: its `<sounds>`, and its own `<icon>`s named by `icon()`. */
class ThemeSoundsIconsTest {

    private val source = testData("material-light.xml")

    // <sounds>, last; a class a <sound>, a later version's warned of and kept
    @Test
    fun soundsAreRead() {
        fun with(sounds: String) = source.replace("</theme>", "$sounds\n</theme>")
        val t = ThemeReader.theme(with("<sounds><sound key=\"letter\" src=\"tap.wav\"/><sound key=\"future\" src=\"f.ogg\" volume=\"50%\"/><sound key=\"space\" src=\"s.mp3\"/></sounds>"))
        assertTrue(t is Parsed.Ok, "${t.problems()}")
        assertEquals(listOf("letter" to "tap.wav", "future" to "f.ogg", "space" to "s.mp3"), t.value.soundFiles)
        assertEquals(mapOf(SoundKey.LETTER to "tap.wav", SoundKey.SPACE to "s.mp3"), t.value.sounds)
        assertEquals(
            listOf("<sound volume=> is not supported by this version, ignored", "<sound key=\"future\"> is not supported by this version, ignored"),
            t.warnings().map { it.message },
        )
        // its other version keeps them
        assertEquals(t.value.soundFiles, t.value.variant(!t.value.dark).soundFiles)
        assertEquals(listOf("<sounds x=> is not supported by this version, ignored"), warnings(with("<sounds x=\"1\"/>")))
        assertTrue(warnings(with("<sounds/>")).isEmpty())
        // twice, a class twice, over 16, a missing attribute, a bad file name, another element: refused
        assertEquals(listOf("<sounds> given twice"), problems(with("<sounds/><sounds/>")))
        assertEquals(
            listOf("the sound letter is given twice"),
            problems(with("<sounds><sound key=\"letter\" src=\"a.wav\"/><sound key=\"letter\" src=\"b.wav\"/></sounds>")),
        )
        val many = (1..17).joinToString("") { "<sound key=\"k$it\" src=\"$it.wav\"/>" }
        assertEquals(listOf("over 16 sounds"), problems(with("<sounds>$many</sounds>")))
        assertEquals(listOf("<sound>: src= is required"), problems(with("<sounds><sound key=\"letter\"/></sounds>")))
        assertEquals(listOf("<sound>: key= is required"), problems(with("<sounds><sound src=\"a.wav\"/></sounds>")))
        assertTrue(problems(with("<sounds><sound key=\"letter\" src=\"a/b.wav\"/></sounds>")).single().contains("src="))
        // a name of 128 characters, one outside the BMP counted as one
        fun named(n: Int) = with("<sounds><sound key=\"letter\" src=\"${"\uD83C\uDFB9".repeat(n)}.wav\"/></sounds>")
        assertEquals(1, problems(named(125)).size)
        assertEquals(emptyList(), problems(named(124)))
        assertTrue(problems(with("<sounds><sound key=\"Letter!\" src=\"a.wav\"/></sounds>")).single().contains("key="))
        assertEquals(listOf("<noise> is not allowed in <sounds>"), problems(with("<sounds><noise/></sounds>")))
        // a <sound> of its own, out of <sounds>: no longer reserved
        assertTrue(problems(with("<sound key=\"letter\" src=\"a.wav\"/>")).single().contains("<sound> is not allowed in <theme>"))
        // last: after <icon>
        val icon = "<icon name=\"backspace\" src=\"b.svg\"/>"
        assertTrue(problems(with("<sounds/>$icon")).single().contains("<icon> is out of order"))
        assertTrue(ThemeReader.theme(with("$icon<sounds/>")) is Parsed.Ok)
    }

    // icon() names the app's icons or the theme's own; an <icon> drawn nowhere warned of
    @Test
    fun aThemesOwnIcons() {
        val star = "<icon name=\"star\" src=\"star.svg\"/>"
        val t = ThemeReader.theme(withStyle("<style select=\"*/space\" space-content=\"icon(star)\"/>$star"))
        assertTrue(t is Parsed.Ok, "${t.problems()}")
        assertTrue(t.warnings().isEmpty(), "${t.warnings()}")
        // replacing the app's: drawn, no warning
        assertTrue(warnings(source.replace("</theme>", "<icon name=\"backspace\" src=\"b.svg\"/>\n</theme>")).isEmpty())
        // a new name nothing names
        assertEquals(
            listOf("<icon name=\"star\"> is no icon of the app's and no icon() names it: it is not drawn"),
            warnings(source.replace("</theme>", "$star\n</theme>")),
        )
    }

    private fun keys(inner: String) =
        source.replace("</theme>", "<sounds><sound key=\"keys\" src=\"a.wav\">$inner</sound></sounds>\n</theme>")

    // `<sound key="keys">`'s `<key select src>`, in <style>'s words for a key
    @Test
    fun singleKeysSoundsAreReadAndWritten() {
        val sounds = "<sounds><sound key=\"letter\" src=\"tap.wav\"/><sound key=\"keys\" src=\"a.wav\"><key select=\"qwerty/a, */shift\" src=\"a.wav\"/><key select=\"qwerty/s\" src=\"s.wav\"/></sound></sounds>"
        val read = ThemeReader.theme(source.replace("</theme>", "$sounds\n</theme>"))
        assertTrue(read.warnings().isEmpty(), "${read.warnings()}")
        val t = read.ok()
        // as an older version keeps them, which reads the five kinds alone
        assertEquals(listOf("letter" to "tap.wav", "keys" to "a.wav"), t.soundFiles)
        assertEquals(mapOf(SoundKey.LETTER to "tap.wav"), t.sounds)
        assertEquals(listOf("a.wav", "s.wav"), t.keySounds.map { it.file })
        val text = ThemeWriter.write(t)
        val written = "    <sound key=\"keys\" src=\"a.wav\">\n      <key select=\"qwerty/a, */shift\" src=\"a.wav\"/>\n      <key select=\"qwerty/s\" src=\"s.wav\"/>\n    </sound>\n"
        assertTrue(written in text, text)
        assertEquals(t.keySounds, ThemeReader.theme(text).ok().keySounds)
        assertEquals("/p/s.wav", t.withPaths { "/p/$it" }.keySounds[1].file)
        assertEquals(t.keySounds, t.variant(!t.dark).keySounds)
        // an older version's export: none left
        val old = ThemeReader.theme(keys(""))
        assertTrue(old.warnings().isEmpty())
        assertTrue(old.ok().keySounds.isEmpty())
    }

    @Test
    fun aSingleKeysSoundThatDoesNotSayWhichIsRefused() {
        fun oneKey(select: String) = problems(keys("<key select=\"$select\" src=\"a.wav\"/>"))
        assertEquals(listOf("select=\"qwerty/\" is no selector"), oneKey("qwerty/"))
        for (s in listOf("@dark qwerty/a", "qwerty/a:pressed", "qwerty/a label", "popup", "qwerty/a, bar")) {
            assertEquals(listOf("select=\"$s\": a key's sound is chosen by the key alone, no scene, state or part"), oneKey(s))
        }
        assertTrue(problems(keys("<key src=\"a.wav\"/>")).single().contains("select= is required"))
        assertTrue(problems(keys("<key select=\"qwerty/a\"/>")).single().contains("src= is required"))
        assertTrue(problems(keys("<key select=\"qwerty/a\" src=\"a/b.wav\"/>")).single().contains("src="))
        val many = (0 until 257).joinToString("") { "<key select=\"qwerty/k$it\" src=\"a.wav\"/>" }
        assertEquals(listOf("over 256 single keys' sounds"), problems(keys(many)))
        assertEquals(listOf("over 1000 selectors in <sounds>"), oneKey((0..1000).joinToString(", ") { "qwerty/k$it" }))
        // a later version's
        assertEquals(
            listOf("<key volume=> is not supported by this version, ignored"),
            warnings(keys("<key select=\"qwerty/a\" src=\"a.wav\" volume=\"1\"/>")),
        )
        assertEquals(listOf("<chord> in <sound> is not supported by this version, ignored"), warnings(keys("<chord src=\"a.wav\"/>")))
        assertEquals(
            listOf("<key> in <sound> is not supported by this version, ignored"),
            warnings(keys("").replace("key=\"keys\" src=\"a.wav\">", "key=\"letter\" src=\"a.wav\"><key select=\"qwerty/a\" src=\"b.wav\"/>")),
        )
    }

    @Test
    fun aKeysOwnSoundIsTheMostSpecificThatSelectsIt() {
        val t = ThemeReader.theme(
            keys(
                "<key select=\"qwerty/a\" src=\"a.wav\"/><key select=\"key.letter\" src=\"any.wav\"/><key select=\"*/shift\" src=\"shift.wav\"/>" +
                    "<key select=\"key.function\" src=\"fn.wav\"/><key select=\"qwerty/s\" src=\"s1.wav\"/><key select=\"qwerty/s\" src=\"s2.wav\"/><key select=\"k18/d\" src=\"d.wav\"/>",
            ),
        ).ok()
        fun own(id: String, base: String? = null) =
            t.keySound(Selector.Target("key", "qwerty", id, null, setOf("letter"), base = base))
        assertEquals("a.wav", own("a"))
        assertEquals("any.wav", own("d"), "another board's d")
        assertEquals("s2.wav", own("s"), "the later of two as specific")
        assertEquals("d.wav", own("d", base = "k18"), "the user's own layout made on it")
        assertEquals("shift.wav", t.keySound(Selector.Target("key", "qwerty", "shift", "shift", setOf("function"))))
        assertEquals(null, ThemeReader.theme(source).ok().keySound(Selector.Target("key", "qwerty", "a", null, setOf("letter"))))
    }

    // the import's limits over all of a theme's sound files
    @Test
    fun aThemesSoundsAreHeldToANumberAndASizeDecoded() {
        fun info(channels: Int, rate: Int, ms: Int) = SoundFile.Info(SoundFile.Format.WAV, channels, rate, ms)
        assertEquals(192_000L, info(2, 48000, 1000).decoded)
        assertEquals(null, SoundFile.over(emptyList()))
        assertEquals(null, SoundFile.over(List(64) { info(1, 44100, 1000) }))
        assertEquals(SoundFile.Over.FILES, SoundFile.over(List(65) { info(1, 8000, 10) }))
        assertEquals(SoundFile.Over.DECODED, SoundFile.over(List(46) { info(2, 48000, 1000) }))
    }
}
