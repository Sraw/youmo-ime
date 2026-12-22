/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

import org.fcitx.fcitx5.android.scene.Problems
import org.fcitx.fcitx5.android.scene.theme.ThemeReader.atMost
import org.fcitx.fcitx5.android.scene.theme.ThemeReader.ignored
import org.fcitx.fcitx5.android.scene.theme.ThemeReader.namespace
import org.fcitx.fcitx5.android.scene.xml.Attributes
import org.fcitx.fcitx5.android.scene.xml.XmlElement

/** A theme's `<sounds>`: a kind of key's file, and under `keys` single keys' (080-key-sounds). */
internal object SoundsReader {
    private const val MAX_KEY_SOUNDS = 256
    private const val MAX_SOUND_SELECTORS = 1000
    private val SOUND_KEY = Regex("[a-z][a-z0-9-]{0,31}")

    /** Each kind's file as written, and the single keys'. */
    fun read(els: List<XmlElement>, p: Problems): Pair<List<Pair<String, String>>, List<KeySound>> {
        if (els.size > 1) p.add(els[1].line, "<sounds> given twice")
        val el = els.firstOrNull() ?: return emptyList<Pair<String, String>>() to emptyList()
        el.attributes.keys.filter { !namespace(it) }
            .forEach { p.warn(el.line, ignored("<sounds $it=>")) }
        val out = ArrayList<Pair<String, String>>()
        var keys = emptyList<KeySound>()
        for (s in atMost(el.children, SoundFile.MAX_SOUNDS, p, "sounds")) {
            val (key, src) = sound(s, p) ?: continue
            if (out.any { it.first == key }) p.add(s.line, "the sound $key is given twice")
            if (key == SoundKey.SINGLE) {
                keys = keySounds(s, p)
            } else {
                if (SoundKey.of(key) == null) p.warn(s.line, ignored("<sound key=\"$key\">"))
                s.children.forEach { p.warn(it.line, ignored("<${it.name}> in <sound>")) }
            }
            out += key to src
        }
        return out to keys
    }

    private fun keySounds(el: XmlElement, p: Problems): List<KeySound> {
        el.children.filter { it.name != "key" }.forEach { p.warn(it.line, ignored("<${it.name}> in <sound>")) }
        val out = atMost(el.all("key"), MAX_KEY_SOUNDS, p, "single keys' sounds").mapNotNull { keySound(it, p) }
        if (out.sumOf { it.selectors.size } > MAX_SOUND_SELECTORS) p.add(el.line, "over $MAX_SOUND_SELECTORS selectors in <sounds>")
        return out
    }

    private fun keySound(el: XmlElement, p: Problems): KeySound? {
        el.attributes.keys.filter { it != "select" && it != "src" && !namespace(it) }.forEach { p.warn(el.line, ignored("<key $it=>")) }
        val a = Attributes(el, p)
        val select = a.required("select")
        val file = a.matching("src", ThemeReader.FILE, "a file name") ?: a.required("src")
        if (select == null) return null
        val selectors = Selector.parseList(select) ?: return null.also { p.add(el.line, "select=\"$select\" is no selector") }
        if (!selectors.all(::keyAlone)) {
            p.add(el.line, "select=\"$select\": a key's sound is chosen by the key alone, no scene, state or part")
        }
        return file?.let { KeySound(selectors, it) }
    }

    private fun sound(s: XmlElement, p: Problems): Pair<String, String>? {
        if (s.name != "sound") return null.also { p.add(s.line, "<${s.name}> is not allowed in <sounds>") }
        val a = Attributes(s, p)
        val key = a.matching("key", SOUND_KEY, "a sound's class") ?: a.required("key")
        val src = a.matching("src", ThemeReader.FILE, "a file name") ?: a.required("src")
        s.attributes.keys.filter { it != "key" && it != "src" && !namespace(it) }
            .forEach { p.warn(s.line, ignored("<sound $it=>")) }
        return if (key != null && src != null) key to src else null
    }

    private fun keyAlone(s: Selector) = s.widget == "key" && s.scenes.isEmpty() && s.states.isEmpty() && s.part == null
}
