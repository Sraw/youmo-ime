/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.guide

import androidx.test.core.app.ApplicationProvider
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustGuide
import org.fcitx.fcitx5.android.guide.Uses
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/**
 * Every page has its pictures, light and dark, and its words in each language; the pages and pictures stay few and small.
 * contract: the resources and files these name, which mutation of the code does not see.
 */
@RunWith(RobolectricTestRunner::class)
class IntroPagesTest {

    private val res = ApplicationProvider.getApplicationContext<android.content.Context>().resources

    private fun names(dir: String): Set<String> {
        val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/res/$dir/strings.xml"))
        val nodes = doc.getElementsByTagName("string")
        return (0 until nodes.length).map { nodes.item(it).attributes.getNamedItem("name").nodeValue }.toSet()
    }

    @Test
    fun eachPageHasBothPicturesAndItsWordsInThreeLanguages() {
        val languages = listOf("values", "values-zh-rCN", "values-zh-rTW").associateWith(::names)
        for (page in IntroPages.PAGES) {
            val picture = res.getResourceEntryName(page.drawable)
            for (dir in listOf("drawable-nodpi", "drawable-night-nodpi")) {
                assertTrue("$dir/$picture", File("src/main/res/$dir/$picture.webp").isFile)
            }
            for (text in listOf(page.title, page.body, page.alt)) {
                val name = res.getResourceEntryName(text)
                languages.forEach { (dir, has) -> assertTrue("$dir: $name", name in has) }
            }
        }
    }

    @Test
    fun everyPageNamedIsOneAndEachIsShownSomewhere() {
        val named = IntroPages.GUIDE + IntroPages.STAND_INS.values + IntroPages.INTROS.flatMap { it.second }
        named.forEach { assertTrue(it, IntroPages.page(it) != null) }
        assertEquals(IntroPages.PAGES.map { it.id }.toSet(), named.toSet())
    }

    // 拆字 on the grouped keys and 乱序17: the page of each user's keyboard, one in the guide and one in 0.7.0's intro
    @Test
    fun eachUserSeesTheChaiziPageOfTheirKeyboard() {
        val pinyin = InputMethodCatalog.PINYIN
        val shuangpin = InputMethodCatalog.SHUANGPIN
        fun guide(uses: Uses) = RustGuide.shownTo(IntroPages.guide(), uses).map { it.id }.filter { "chaizi" in it }
        fun intro(uses: Uses) = RustGuide.shownTo(IntroPages.intros().single { it.version == "0.7.0" }, uses).pages.map { it.id }.filter { "chaizi" in it }
        val full = Uses(listOf(pinyin))
        val nine = Uses(listOf(pinyin), ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS))
        val sp = Uses(listOf(shuangpin), ImKeyboards.Chosen(shuangpin = ImKeyboard.KEYS14))
        assertEquals(listOf("chaizi"), guide(full))
        assertEquals(listOf("chaizi_keys"), guide(nine))
        assertEquals(listOf("chaizi_sp"), guide(sp))
        assertEquals(emptyList<String>(), intro(full))
        assertEquals(listOf("keys_chaizi"), intro(nine))
        assertEquals(listOf("sp_chaizi"), intro(sp))
    }

    // a fourth only with the user's say, never a fifth; the guide has its own three
    @Test
    fun aVersionHasThreePagesAtMostAndTheGuideThree() {
        IntroPages.INTROS.forEach { (version, ids) -> assertTrue("$version: ${ids.size}", ids.size <= SOFT_CAP) }
        assertTrue(IntroPages.GUIDE.size <= SOFT_CAP)
    }

    @Test
    fun versionsAreOldToNewAndOnce() {
        val versions = IntroPages.INTROS.map { it.first }
        assertEquals(versions.distinct(), versions)
        assertEquals(versions.last(), IntroPages.newest)
    }

    @Test
    fun eachPictureIs60KbAtMost() {
        val pictures = listOf("drawable-nodpi", "drawable-night-nodpi").flatMap { dir ->
            File("src/main/res/$dir").listFiles().orEmpty().filter { it.name.startsWith("intro_") }
        }
        assertEquals(IntroPages.PAGES.map { res.getResourceEntryName(it.drawable) }.distinct().size * 2, pictures.size)
        pictures.forEach { assertTrue("${it.path}: ${it.length()}", it.length() <= MAX_BYTES) }
    }

    /** intro_shots.py --placeholder marks its pictures: a page whose shot is not taken yet cannot ship. */
    @Test
    fun noPictureIsAPlaceholder() {
        val mark = "youmo-intro-placeholder".toByteArray()
        listOf("drawable-nodpi", "drawable-night-nodpi").flatMap { dir ->
            File("src/main/res/$dir").listFiles().orEmpty().filter { it.name.startsWith("intro_") }
        }.forEach { picture ->
            val bytes = picture.readBytes()
            assertTrue(picture.path, bytes.indices.none { at -> mark.indices.all { bytes.getOrNull(at + it) == mark[it] } })
        }
    }

    private companion object {
        const val SOFT_CAP = 3
        const val MAX_BYTES = 60 * 1024L
    }
}
