/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.app.Application
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Build
import android.os.PatternMatcher
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.pinyin.dict.PinyinDictionary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** Opening a downloaded dictionary offers the app for every kind it imports, a word pack, a resource pack and a backup too. */
@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class)
class DictionaryIntentFilterTest {

    @Test
    fun theViewFilterNamesEveryDictionaryExtension() {
        val data = viewFilter().getElementsByTagName("data")
        val attributes = (0 until data.length).map { data.item(it) as Element }
        val patterns = attributes.map { it.getAttributeNS(ANDROID_NS, "pathPattern") }
        val suffixes = attributes.map { it.getAttributeNS(ANDROID_NS, "pathSuffix") }
        for (ext in PinyinDictionary.Type.entries.map { it.ext } + listOf("youmopack", "youmobackup", "theme", "layout")) {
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

    /** What each sender's intent has: the filters are matched as the system matches them, on the oldest Android and a new one. */
    @Test
    @Uat("ST-535", "ST-536")
    fun aThemeOrLayoutIsOfferedTheAppHoweverItIsSent() {
        val filters = viewFilters().map(::intentFilter)
        fun offered(uri: String, type: String?): Boolean =
            filters.any { it.match(Intent.ACTION_VIEW, type, Uri.parse(uri).scheme, Uri.parse(uri), setOf(Intent.CATEGORY_DEFAULT), "test") > 0 }
        for (ext in listOf("theme", "layout")) {
            for (uri in listOf("content://files/Download/mine.$ext", "file:///sdcard/Download/mine.v2.1.$ext", "content://files/Download/%E6%88%91%E7%9A%84.$ext")) {
                for (type in listOf("application/octet-stream", "application/zip", "application/xml", "*/*")) assertTrue("$uri $type", offered(uri, type))
            }
        }
        val opaque = "content://media/external/downloads/7"
        assertTrue(offered(opaque, "application/octet-stream"))
        assertTrue(offered(opaque, "*/*"))
        // no filter for these two: every zip and xml of the phone would offer the app
        assertFalse(offered(opaque, "application/zip"))
        assertFalse(offered(opaque, "application/xml"))
        for ((name, type) in listOf("a.zip" to "application/zip", "a.xml" to "text/xml", "a.jpg" to "image/jpeg", "a.pdf" to "application/pdf", "theme" to "text/plain")) {
            assertFalse(name, offered("content://files/Download/$name", type))
        }
    }

    // as the package parser reads it
    private fun intentFilter(element: Element) = IntentFilter().apply {
        val sdk = Build.VERSION.SDK_INT
        fun each(tag: String, use: (Element) -> Unit) = element.getElementsByTagName(tag).let { d -> (0 until d.length).forEach { use(d.item(it) as Element) } }
        fun Element.android(name: String) = getAttributeNS(ANDROID_NS, name).takeIf { it.isNotEmpty() }
        each("action") { addAction(it.android("name")) }
        each("category") { addCategory(it.android("name")) }
        each("data") { d ->
            d.android("scheme")?.let(::addDataScheme)
            d.android("mimeType")?.let(::addDataType)
            d.android("host")?.let { addDataAuthority(it, null) }
            // a resource's escapes: two backslashes are one
            d.android("pathPattern")?.let { addDataPath(it.replace("""\\""", """\"""), PatternMatcher.PATTERN_SIMPLE_GLOB) }
            if (sdk >= Build.VERSION_CODES.S) d.android("pathSuffix")?.let { addDataPath(it, PatternMatcher.PATTERN_SUFFIX) }
        }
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
