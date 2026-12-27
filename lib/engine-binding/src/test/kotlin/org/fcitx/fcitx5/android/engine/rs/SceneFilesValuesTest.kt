/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import kotlin.random.Random
import org.fcitx.fcitx5.android.pack.TestPacks
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Meta
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

/** The files users have and those shipped, asked every way the app asks: each value whole on this side of the bytes. What is read of a file is the Rust crates' own tests'. */
class SceneFilesValuesTest {
    @get:Rule
    val t = Told()

    // [what] of the [i]th file, all of its answer in a digest
    private fun told(what: String, i: Int, answer: Answer<Any?>) = told(what, i, answer, ::dump)

    private fun <T> told(what: String, i: Int, answer: Answer<T>, words: (T) -> String) {
        val said = when (answer) {
            is Answer.Of -> words(answer.value)
            is Answer.Broken -> return t.plusAssign("$what $i broken: ${answer.why.take(WHY)}")
            Answer.NoLibrary -> error("no library")
        }
        t += "$what $i ${said.length} ${TestPacks.sha256(said.toByteArray()).take(DIGITS)}"
    }

    private fun idOf(text: String) = (SceneFiles.layoutRead(text).orNull() as? Parsed.Ok)?.value?.id

    @Test
    fun layouts() = UserFiles.layouts.forEachIndexed { i, text ->
        val id = idOf(text) ?: "qwerty"
        val pack = if (i % 3 == 0) UserFiles.fragments else emptyMap()
        val theme = ThemeSource(UserFiles.themes[i % UserFiles.themes.size], i % 2 == 0, SystemColors.NONE).takeIf { i % 4 == 0 }
        told("read", i, SceneFiles.layoutRead(text))
        told("check", i, SceneFiles.layoutCheck(text, VERSIONS[i % VERSIONS.size], theme, strict = i % 2 == 0))
        for (from in SceneFiles.From.entries) told("drawn ${from.name}", i, SceneFiles.layoutDrawn(id, text, from, VERSIONS[i % VERSIONS.size], pack))
        val env = Env(1080.0, 720.0, 2.625, landscape = i % 2 == 0, input = Input(ime = "table", table = "wbx", composing = i % 3 == 0))
        told("rows", i, SceneFiles.layoutRows(LayoutDrawn.Texts(text, UserFiles.fragments), env))
        told("cells", i, SceneFiles.layoutCells(text))
        val listed = id.takeIf { it in UserFiles.boards } ?: "zhuyin"
        told("convert", i, SceneFiles.packConvert("主题", Meta("我", "1.0", null, "0.6.0", null).takeIf { i % 2 == 0 }, listed, text, pack, VERSIONS[0], "mine".takeIf { i % 3 == 0 }))
        told("separator", i, SceneFiles.packSeparator(text, pack))
    }

    @Test
    fun themes() = UserFiles.themes.forEachIndexed { i, text ->
        val system = if (i % 2 == 0) SystemColors.NONE else SystemColors(mapOf("primary" to Argb(0xff123456.toInt())), mapOf("primary" to Argb(0xffabcdef.toInt())))
        told("read", i, SceneFiles.themeRead(text, system, "0.8.1", LookTheme.MAX_STYLES))
        told("later", i, SceneFiles.themeLater(text.replace(Regex("(<theme[^>]* version=)\"[^\"]*\""), "$1\"5.0\""), "0.8.1"))
        told("blank", i, SceneFiles.themeBlank(text.replace("</theme>", "<style select=\"*/enter\" hidden=\"true\"/></theme>"), system, emptyMap()))
    }

    @Test
    fun looks() = repeat(LOOKS) { i ->
        val r = Random(i)
        val file = ThemeLookFile(RandomLooks.names.random(r), r.nextBoolean(), RandomLooks.look(r))
        val saved = SceneFiles.lookSaved(file).orNull()!!
        val read = SceneFiles.lookRead(saved)
        // what is written is what is read, but for what a file cannot say: a value past its range, half a character
        (read.orNull() as? Parsed.Ok)?.let { assertEquals(saved, SceneFiles.lookSaved(it.value).orNull()) }
        told("saved", i, SceneFiles.lookSaved(file))
        told("read", i, read)
        told("xml", i, SceneFiles.lookXml(file))
        told("raised", i, SceneFiles.lookRaised(saved))
    }

    @Test
    fun media() {
        // the last bit of an arc's sines is the machine's
        UserFiles.icons.forEachIndexed { i, (_, b) -> told("icon", i, SceneFiles.iconRead(b.decodeToString())) { DECIMAL.replace(dump(it)) { m -> "%.9f".format(m.value.toDouble()) } } }
        UserFiles.sounds.forEachIndexed { i, (name, b) -> told("sound", i, SceneFiles.soundRead(name, b)) }
        UserFiles.pictures.forEachIndexed { i, (_, b) -> told("raster", i, SceneFiles.rasterHeader(b)) }
    }

    private companion object {
        const val LOOKS = 60
        const val DIGITS = 16
        const val WHY = 60
        val VERSIONS = listOf("0.8.1", "0.6.0", "99.0.0")
        val DECIMAL = Regex("-?[0-9]+\\.[0-9]+(E-?[0-9]+)?")
    }
}
