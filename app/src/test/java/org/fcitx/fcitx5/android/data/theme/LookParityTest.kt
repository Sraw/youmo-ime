/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.fcitx.fcitx5.android.ThemeSerializationTest
import org.fcitx.fcitx5.android.input.keyboard.ThemeLookSamples
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.look.ThemeLookReader
import org.fcitx.fcitx5.android.scene.look.ThemeLookWriter
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.util.zip.ZipFile

/**
 * What Kotlin makes of themes 3.0 and older, for the Rust look: parity/looks/looks-in.txt, a file's text a line, and
 * looks.tsv, its [answer]. `-Pparity.record=true` writes both anew; `LOOKS_RUN=<dir>` writes there instead, with
 * `LOOKS_COUNT` made-up themes. contract: read by lib/engine-rs/scene/tests/looks.rs.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class LookParityTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val scene = File(System.getProperty("scene.src")!!)

    @Test
    fun theRustLookHasTheseAnswers() {
        val run = System.getenv("LOOKS_RUN")
        val dir = File(run ?: (System.getProperty("parity.dir")!! + "/looks"))
        val input = File(dir, "looks-in.txt")
        val answers = File(dir, "looks.tsv")
        if (run != null || System.getProperty("parity.record") == "true") {
            val count = System.getenv("LOOKS_COUNT")?.toInt() ?: COMMITTED
            val cases = (real() + LookCases.edges() + LookCases.random(count) +
                listOfNotNull(run?.let { LookCases.long() })).distinct()
            dir.mkdirs()
            input.writeText(cases.joinToString("") { escaped(it) + "\n" })
            answers.writeText(cases.joinToString("") { answer(it) + "\n" })
            return
        }
        // through bytes as the file went: half a surrogate pair is written `?`
        val made = input.readLines().map { answer(unescaped(it)).encodeToByteArray().decodeToString() }
        val said = answers.readLines()
        assertEquals("$answers: lines", said.size, made.size)
        said.zip(made).forEachIndexed { i, (then, now) -> assertEquals("$answers line ${i + 1}", then, now) }
    }

    /** Every theme 3.0 and older of the app, its tests and the theme maker. */
    private fun real(): List<String> {
        val migration = Json.parseToJsonElement(ThemeMakerTestdata.file("migration.json").readText()).jsonObject
        val samples = ThemeLookSamples(tmp.root).all().map {
            ThemeLookFile(it.name, it.isDark, it.look.mapFiles(LookTheme::fileName))
        }
        val files = listOf(
            File(scene, "commonTest/data/look-3.0.json"),
            File(scene, "../../../app/src/test/resources/backups/full-start/external/theme/from-app.json"),
            ThemeMakerTestdata.file("theme.json"),
        )
        return files.map { it.readText() } +
            listOf("from-app.theme", "from-web.theme", "from-app-2.1.theme").map(::zipped) +
            migration.values.map { it.toString() } +
            with(ThemeSerializationTest.Fixtures) { listOf(v1, v1NoBackgroundImage, v2, v21) } +
            TestThemes.builtins.map { (name, t) -> ThemeLookWriter.write(ThemeLookFile(name, t.isDark, t.look)) } +
            samples.map(ThemeLookWriter::write)
    }

    private fun zipped(name: String): String = ZipFile(ThemeMakerTestdata.file(name)).use { zip ->
        zip.getInputStream(zip.entries().asSequence().single { it.name.endsWith(".json") }).readBytes().decodeToString()
    }

    /**
     * Apart by tabs: the reader's word (`ok`, or its problems), the app's (`ok`, `ok older`, or why not), then of the
     * theme either read: theme.xml, its files' names, the json as [ThemeLookWriter] writes it and as the app saves it.
     */
    private fun answer(text: String): String {
        val read = ThemeLookReader.read(text)
        val app = runCatching { CustomThemeSerializer.read(text) }
        val theme = (read as? Parsed.Ok)?.value
            ?: app.getOrNull()?.first?.let { ThemeLookFile(it.name, it.isDark, it.look) }
        val said = if (read is Parsed.Failed) read.problems.joinToString("; ") else "ok"
        val fields = mutableListOf(said, app.fold({ (_, older) -> if (older) "ok older" else "ok" }, ::refusal))
        if (theme != null) {
            fields += LookTheme.xml(theme.look, LookTheme.themeName(theme.name), theme.dark)
            fields += LookTheme.fileNames(theme.look).entries.joinToString("\n") { (path, name) -> "$path $name" }
            fields += ThemeLookWriter.write(theme)
            fields += CustomThemeSerializer.write(Theme.Custom(theme.name, theme.dark, theme.look))
        }
        return fields.joinToString("\t", transform = ::escaped)
    }

    private fun refusal(e: Throwable): String = when {
        e is CustomThemeSerializer.UnknownVersion -> "version ${e.version}"
        // a 1.0-2.1 file's
        e.message.orEmpty().endsWith("is missing in the map.") || e.message == "a field is not what it is to be" -> "older"
        // kotlinx's own, whose class is internal
        e::class.java.simpleName == "JsonDecodingException" -> "json"
        e is SerializationException -> "look ${e.message}"
        else -> "older"
    }

    // as youmo-golden's
    private fun escaped(s: String) =
        s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")

    private fun unescaped(s: String) = Regex("""\\(.)""").replace(s) {
        when (val c = it.groupValues[1]) {
            "t" -> "\t"
            "n" -> "\n"
            "r" -> "\r"
            else -> c
        }
    }

    private companion object {
        const val COMMITTED = 120
    }
}
