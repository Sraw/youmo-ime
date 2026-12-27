/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.RandomLooks
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.look.ThemeLookReader
import org.fcitx.fcitx5.android.scene.look.ThemeLookWriter
import java.io.File
import kotlin.random.Random

/** Themes 3.0 made up, written by [ThemeLookWriter], read and converted; the committed one too; each whole or spoiled. */
object LookSameness : SceneSamenessTest.Part {
    override val kind = "look"

    private val committed by lazy { File(System.getProperty("scene.src")!!, "commonTest/data/look-3.0.json").readText() }

    // a member's value, or the member whole
    private val value = Regex(""":\s*("[^"]*"|-?\d+|true|false|null|\[[^\]]*])""")
    private val member = Regex(""""\w+":\s*(?:"[^"]*"|-?\d+|true|false|null),""")

    override fun cases(count: Int, folder: SamenessFolder) = (0..count).asSequence().map { i ->
        val r = Random(i)
        val whole = when {
            i == 0 -> committed
            r.nextInt(10) == 0 -> committed
            else -> ThemeLookWriter.write(ThemeLookFile(RandomLooks.names.random(r), r.nextBoolean(), RandomLooks.look(r)))
        }
        val text = if (i == 0) whole else spoiled(whole, r)
        SceneSamenessTest.Case(listOf(text), answer(text))
    }

    private fun spoiled(text: String, r: Random): String = RandomLooks.escapedHalves(
        when (r.nextInt(8)) {
            0 -> RandomLooks.typo(text, r)
            1 -> changed(text, value, r) { ":" + RandomLooks.values.random(r) }
            2 -> changed(text, member, r) { "" }
            3 -> changed(text, member, r) { it + it }
            else -> text
        },
    )

    private fun changed(text: String, what: Regex, r: Random, to: (String) -> String): String {
        val m = what.findAll(text).toList().random(r)
        return text.replaceRange(m.range, to(m.value))
    }

    private fun answer(text: String): List<String> = when (val read = ThemeLookReader.read(text)) {
        is Parsed.Failed -> listOf(read.problems.joinToString("; "))
        is Parsed.Ok -> read.value.let { file ->
            listOf(
                "ok",
                LookTheme.xml(file.look, LookTheme.themeName(file.name), file.dark),
                LookTheme.fileNames(file.look).entries.joinToString("\n") { (path, name) -> "$path $name" },
                ThemeLookWriter.write(file),
            )
        }
    }
}
