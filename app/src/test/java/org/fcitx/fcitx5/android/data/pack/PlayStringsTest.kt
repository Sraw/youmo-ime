/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Test
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** Unit tests run the debug build, so the play build's overrides are read from its sources. */
class PlayStringsTest {

    private fun strings(dir: String): Map<String, String> {
        val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/$dir/strings.xml"))
        val nodes = doc.getElementsByTagName("string")
        return (0 until nodes.length).associate { nodes.item(it).attributes.getNamedItem("name").nodeValue to nodes.item(it).textContent }
    }

    @Test
    fun `the play build never tells the user to import the text pack while Play brings it`() {
        for (locale in listOf("values", "values-zh-rCN", "values-zh-rTW")) {
            val said = strings("play/res/$locale")["pack_text_needed_short"]
            assertNotNull(locale, said)
            for (word in listOf("import", "导入", "匯入")) assertFalse("$locale: $said", said!!.contains(word, ignoreCase = true))
            assertNotNull(locale, strings("main/res/$locale")["pack_text_needed_short"])
        }
    }
}
