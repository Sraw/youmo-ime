/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Fixtures.ok
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.theme.ThemeReader
import org.fcitx.fcitx5.android.scene.xml.Xml
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

// the engine's own reader of the XML the formats use, its errors with lines
class XmlTest {

    @Test
    fun elementsAttributesAndLines() {
        val root = Xml.parse(
            """
            <?xml version="1.0"?>
            <!-- a comment -->
            <a x="1" y='two'>
              <b/>
              <c z="&lt;&amp;&gt;&quot;&apos;&#65;&#x1F600;"> </c>
            </a>
            """.trimIndent(),
        ).ok()
        assertEquals("a", root.name)
        assertEquals(3, root.line)
        assertEquals("1", root["x"])
        assertEquals("two", root["y"])
        assertEquals(listOf("b", "c"), root.children.map { it.name })
        val c = root.all("c").single()
        assertEquals("<&>\"'A😀", c["z"])
        assertEquals(5, c.line)
    }

    @Test
    fun strayTextAndNonAsciiNamesAreProblems() {
        // nothing the formats read is text: a stray word is a slip
        // a line ended by LF, by a lone CR (XML 1.0 §2.11), or by CRLF (one line, not two): the stray word on line 3
        for (nl in listOf("\n", "\r", "\r\n")) {
            val p = assertIs<Parsed.Failed>(Xml.parse("<a>$nl<b/>$nl  oops$nl</a>"))
            assertEquals(3, p.problems.single().line, "line end ${nl.map { it.code }}")
            assertTrue(p.problems.single().message.contains("oops"), "${p.problems}")
        }
        assertIs<Parsed.Failed>(Xml.parse("<键/>"))
        assertIs<Parsed.Failed>(Xml.parse("<a 名=\"1\"/>"))
        assertIs<Parsed.Failed>(Xml.parse("<a>&#99999999;</a>"))
    }

    @Test
    fun aPrefixedElementIsAProblemAndXsiAttributesAreLeftAlone() {
        val p = assertIs<Parsed.Failed>(Xml.parse("<l:keyboard xmlns:l=\"x\"/>"))
        assertTrue("prefix" in p.problems.single().message, p.problems.toString())
        // an editor's schemaLocation is no unknown attribute
        val withXsi = Fixtures.qwertySource.replaceFirst(
            "<keyboard ",
            "<keyboard xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"https://youmo-ime/layout/1 layout-1.xsd\" ",
        )
        LayoutReader.layout(withXsi).ok()
    }

    @Test
    fun mismatchedTagIsAProblemOnItsLine() {
        val p = assertIs<Parsed.Failed>(Xml.parse("<a>\n<b>\n</a>"))
        assertEquals(3, p.problems.single().line)
    }

    @Test
    fun duplicateAttributeDoctypeCdataAndTrailingTextAreProblems() {
        assertIs<Parsed.Failed>(Xml.parse("<a x=\"1\" x=\"2\"/>"))
        assertIs<Parsed.Failed>(Xml.parse("<!DOCTYPE a><a/>"))
        assertIs<Parsed.Failed>(Xml.parse("<a><![CDATA[x]]></a>"))
        assertIs<Parsed.Failed>(Xml.parse("<a/><b/>"))
        assertIs<Parsed.Failed>(Xml.parse("<a>"))
        assertIs<Parsed.Failed>(Xml.parse("<a x=1/>"))
        assertIs<Parsed.Failed>(Xml.parse("<a>&nbsp;</a>"))
        assertIs<Parsed.Failed>(Xml.parse(""))
    }

    @Test
    fun tooDeepIsAProblem() {
        val deep = "<a>".repeat(Xml.MAX_DEPTH + 1) + "</a>".repeat(Xml.MAX_DEPTH + 1)
        assertTrue(Xml.parse(deep).problems().isNotEmpty())
    }

    @Test
    fun anAttributeValuesLineBreaksAndTabsAreSpacesButReferencesStay() {
        // XML 1.0 §3.3.3: a select= or shadow= written over two lines still reads as one list
        val a = Xml.parse("<a x=\"1\n2\r\n3\r4\t5\" y=\"6&#10;7\">\n</a>").ok()
        assertEquals("1 2 3 4 5", a["x"])
        assertEquals("6\n7", a["y"])
    }

    @Test
    fun referencesToWhatXmlForbidsAreProblems() {
        for (r in listOf("&#1;", "&#x8;", "&#xB;", "&#x1F;", "&#xFFFE;", "&#xFFFF;")) {
            assertIs<Parsed.Failed>(Xml.parse("<a x=\"$r\"/>"), r)
        }
        Xml.parse("<a x=\"&#9;&#xA;&#xD;&#x20;\"/>").ok()
        // past Unicode, NUL, or a lone surrogate (which would put half a pair in a value): problems, not text
        for (r in listOf("&#0;", "&#1114112;", "&#x110000;", "&#xD800;", "&#xDFFF;")) {
            assertIs<Parsed.Failed>(Xml.parse("<a x=\"$r\"/>"), r)
        }
        Xml.parse("<a x=\"&#x10FFFF;\"/>").ok()
        // written as they are: dropped, before a reference in the value and after one, and between elements, so a value is
        // only ever XML's characters and a file 0.6.0 wrote or read with one still reads
        for (c in listOf('\u0000', '\u0001', '\u000B', '\u001F', '￾', '￿')) {
            assertEquals("ab", Xml.parse("<a x=\"a${c}b\"/>").ok()["x"], c.code.toString())
            assertEquals("&b", Xml.parse("<a x=\"&amp;${c}b\"/>").ok()["x"], c.code.toString())
            assertEquals("a&b", Xml.parse("<a x=\"a${c}&amp;b\"/>").ok()["x"], c.code.toString())
            Xml.parse("<a> $c </a>").ok()
        }
        for (c in listOf('\t', '\n', '\r', ' ', '\uFFFD', '\uFEFF')) assertTrue(Xml.allows(c), c.code.toString())
    }

    @Test
    fun theSizeLimitADoubleHyphenInACommentAndALeadingBom() {
        // a theme comes from anywhere: these are its guards
        assertIs<Parsed.Failed>(Xml.parse("<a>" + " ".repeat(Xml.MAX_CHARS) + "</a>"))
        assertIs<Parsed.Failed>(Xml.parse("<!-- a -- b --><a/>"))
        assertEquals("a", Xml.parse("\uFEFF<a/>").ok().name)
    }

    // where each element and value is, asked for (a pack's qwerty.xml rewritten in place, PackSeparator)
    @Test
    fun offsetsWhereAskedFor() {
        val text = "<!-- <x a=\"no\"/> -->\n<a x = 'one'\n   y=\"t&amp;o\"><b z=\">\"/> </a>"
        val root = Xml.parse(text, offsets = true).ok()
        val a = root.offsets!!
        assertEquals(text.indexOf("<a"), a.from)
        assertEquals(text.indexOf("><b"), a.close)
        assertEquals(text.length, a.to)
        assertEquals("one", text.substring(a.values.getValue("x")))
        assertEquals("t&amp;o", text.substring(a.values.getValue("y")))
        val b = root.children.single().offsets!!
        assertEquals("<b z=\">\"/>", text.substring(b.from, b.to))
        assertEquals(text.indexOf("/> </a>"), b.close)
        assertEquals(null, Xml.parse(text).ok().offsets)
    }

    @Test
    fun anElementOfMoreAttributesThanAnyHasIsRefused() {
        fun of(n: Int) = Xml.parse("<a" + (0 until n).joinToString("") { " xmlns:a$it=\"u\"" } + "/>")
        assertIs<Parsed.Ok<*>>(of(Xml.MAX_ATTRIBUTES))
        assertTrue("over ${Xml.MAX_ATTRIBUTES} attributes" in assertIs<Parsed.Failed>(of(50_000)).problems[0].message)
    }

    @Test
    fun aThemeOfMoreSelectorsThanAnyHasIsRefused() {
        fun of(n: Int) = ThemeReader.theme(Fixtures.withStyle("""<style select="${(0 until n).joinToString(",") { "q/k$it" }}" weight="400"/>"""))
        assertIs<Parsed.Ok<*>>(of(ThemeReader.MAX_SELECTORS - 1000))
        assertEquals("over ${ThemeReader.MAX_SELECTORS} selectors", assertIs<Parsed.Failed>(of(ThemeReader.MAX_SELECTORS + 1)).problems[0].message)
    }
}
