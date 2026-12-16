/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.pinyin.dict.PinyinDictionary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** Opening a downloaded dictionary offers the app for every kind it imports, a word pack, a resource pack and a backup too. */
class DictionaryIntentFilterTest {

    @Test
    fun theViewFilterNamesEveryDictionaryExtension() {
        val data = viewFilter().getElementsByTagName("data")
        val attributes = (0 until data.length).map { data.item(it) as Element }
        val patterns = attributes.map { it.getAttributeNS(ANDROID_NS, "pathPattern") }
        val suffixes = attributes.map { it.getAttributeNS(ANDROID_NS, "pathSuffix") }
        for (ext in PinyinDictionary.Type.entries.map { it.ext } + listOf("youmopack", "youmobackup")) {
            // pathPattern's .* stops at the first dot it can: a path with more dots needs a pattern of its own
            val variants = (1..4).map { """.*\\.""".repeat(it) + ext }.toSet()
            assertEquals(ext, variants, patterns.filter { it.endsWith("""\\.$ext""") }.toSet())
            assertTrue(ext, ".$ext" in suffixes)
        }
    }

    /** A file manager's URI without the name (Samsung's, MediaStore's) and of no type it knows: MainActivity reads what it is. */
    @Test
    @Uat("ST-372")
    fun aNamelessContentUriOfNoKnownTypeIsOpenedToo() {
        val filter = viewFilters().single { !it.hasPaths() }
        val data = filter.getElementsByTagName("data").let { d -> (0 until d.length).map { d.item(it) as Element } }
        assertEquals(listOf("content"), data.map { it.getAttributeNS(ANDROID_NS, "scheme") }.filter { it.isNotEmpty() })
        assertEquals(listOf("application/octet-stream"), data.map { it.getAttributeNS(ANDROID_NS, "mimeType") }.filter { it.isNotEmpty() })
    }

    private fun Element.hasPaths(): Boolean {
        val data = getElementsByTagName("data")
        return (0 until data.length).any { (data.item(it) as Element).getAttributeNS(ANDROID_NS, "pathPattern").isNotEmpty() }
    }

    // :app unit tests run without the merged manifest, so the source one is read
    private fun viewFilter(): Element = viewFilters().single { it.hasPaths() }

    private fun viewFilters(): List<Element> {
        val manifest = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
            .newDocumentBuilder().parse(File("src/main/AndroidManifest.xml")).documentElement
        val filters = manifest.getElementsByTagName("intent-filter")
        return (0 until filters.length).map { filters.item(it) as Element }.filter { filter ->
            val actions = filter.getElementsByTagName("action")
            (0 until actions.length).any {
                (actions.item(it) as Element).getAttributeNS(ANDROID_NS, "name") == "android.intent.action.VIEW"
            }
        }
    }

    companion object {
        private const val ANDROID_NS = "http://schemas.android.com/apk/res/android"
    }
}
