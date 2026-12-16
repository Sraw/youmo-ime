/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.pack.TestPacks
import org.junit.Assert.assertEquals
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import java.io.File

/**
 * What a case's doors answered, held to `resources/told/<class>.<test>.txt` (its first lines, then the rest's digest):
 * an argument or an answer carried over wrong changes it. The rules behind the doors are the Rust crates' own tests'.
 * Every line of a run is in `build/told`; `-Ptold.record=true` writes the files anew.
 */
class Told : TestWatcher() {
    private val lines = ArrayList<String>()

    operator fun plusAssign(said: Any?) {
        lines += show(said).replace("\n", "\\n").replace(LONE) { "\\u%04x".format(it.value[0].code) }
    }

    private fun show(v: Any?): String = when (v) {
        is FloatArray -> show(v.toList())
        is IntArray -> show(v.toList())
        is BooleanArray -> show(v.toList())
        is Array<*> -> show(v.toList())
        is Iterable<*> -> v.joinToString(", ", "[", "]", transform = ::show)
        is Pair<*, *> -> "${show(v.first)} ${show(v.second)}"
        // an object with no words of its own by its class alone
        else -> "$v".replace(HASH, "")
    }

    override fun succeeded(description: Description) {
        if (lines.isEmpty()) return
        val name = "${description.testClass.simpleName}.${description.methodName.replace(Regex("[ ,']+"), "_")}.txt"
        File("build/told").run {
            mkdirs()
            resolve(name).writeText(lines.joinToString("\n", postfix = "\n"))
        }
        val rest = lines.drop(HEAD)
        val told = lines.take(HEAD) + if (rest.isEmpty()) emptyList() else listOf("${rest.size} more, ${TestPacks.sha256(rest.joinToString("\n").toByteArray())}")
        val file = File("src/test/resources/told", name)
        if (System.getProperty("told.record") == "true") {
            file.parentFile.mkdirs()
            file.writeText(told.joinToString("\n", postfix = "\n"))
        }
        assertEquals(name, file.readText(), told.joinToString("\n", postfix = "\n"))
    }

    private companion object {
        const val HEAD = 60
        val HASH = Regex("@[0-9a-f]{5,8}\\b")

        // half of a pair, which no file can hold
        val LONE = Regex("[\\uD800-\\uDBFF](?![\\uDC00-\\uDFFF])|(?<![\\uD800-\\uDBFF])[\\uDC00-\\uDFFF]")
    }
}
