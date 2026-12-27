/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.lang.reflect.Modifier
import kotlin.random.Random
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.layout.Row
import org.fcitx.fcitx5.android.scene.look.RandomLooks
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.theme.BlankKeys
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** What [SceneFiles] answers where there is no value; the values themselves are SceneSamenessTest's. */
class SceneFilesTest {
    private val look = ThemeLookFile("a", false, RandomLooks.look(Random(1)))

    private val questions: Map<String, () -> Answer<Any?>> = mapOf(
        "layoutRead" to { SceneFiles.layoutRead("") },
        "layoutCheck" to { SceneFiles.layoutCheck("", "0.8.1") },
        "layoutDrawn" to { SceneFiles.layoutDrawn("qwerty", "", SceneFiles.From.OWN, "0.8.1") },
        "layoutRows" to { SceneFiles.layoutRows(LayoutDrawn.Texts("", emptyMap()), Env(1.0, 1.0, 1.0)) },
        "layoutCells" to { SceneFiles.layoutCells("") },
        "packConvert" to { SceneFiles.packConvert("a", null, "qwerty", "", emptyMap(), "0.8.1") },
        "packSeparator" to { SceneFiles.packSeparator("", emptyMap()) },
        "themeRead" to { SceneFiles.themeRead("", SystemColors.NONE, null, 1) },
        "themeLater" to { SceneFiles.themeLater("", null) },
        "themeBlank" to { SceneFiles.themeBlank("", SystemColors.NONE, emptyMap()) },
        "blankRule" to { SceneFiles.blankRule() },
        "lookRead" to { SceneFiles.lookRead("") },
        "lookXml" to { SceneFiles.lookXml(look) },
        "lookSaved" to { SceneFiles.lookSaved(look) },
        "lookRaised" to { SceneFiles.lookRaised("") },
        "iconRead" to { SceneFiles.iconRead("") },
        "rasterHeader" to { SceneFiles.rasterHeader(ByteArray(0)) },
        "soundRead" to { SceneFiles.soundRead("a.wav", ByteArray(0)) },
    )

    @After
    fun loadedAgain() {
        TouchLibrary.answerInTests = null
    }

    @Test
    fun everyQuestionIsHere() {
        val asked = SceneFiles::class.java.declaredMethods.filter { Answer::class.java.isAssignableFrom(it.returnType) && Modifier.isPublic(it.modifiers) && '$' !in it.name }
        assertEquals(asked.map { it.name }.toSortedSet(), questions.keys.toSortedSet())
    }

    @Test
    fun withoutTheLibraryEveryQuestionSaysSo() {
        TouchLibrary.answerInTests = { false }
        for ((name, ask) in questions) assertSame(name, Answer.NoLibrary, ask())
        TouchLibrary.answerInTests = { throw UnsatisfiedLinkError("no such door") }
        for ((name, ask) in questions) assertSame(name, Answer.NoLibrary, ask())
    }

    @Test
    fun aBadFileIsNotAMissingLibrary() {
        for ((name, ask) in questions) assertTrue("$name: ${dump(ask())}", ask() is Answer.Of || name == "themeBlank")
        assertTrue(SceneFiles.layoutRead("").orNull() is Parsed.Failed)
        assertEquals(BlankKeys.RULE, SceneFiles.blankRule().orNull())
        assertTrue(SceneFiles.lookRaised("{\"name\":\"a\",\"version\":\"9.0\"}").orNull() is LookRaised.UnknownVersion)
        assertSame(LookRaised.NotJson, SceneFiles.lookRaised("{").orNull())
    }

    @Test
    fun aRefusedLayoutOfTheUsersTellsWhatItsListShows() {
        fun own(text: String) = SceneFiles.layoutDrawn("u-a", text, SceneFiles.From.OWN, "0.8.1").orNull() as LayoutDrawn.Not
        val head = "<keyboard xmlns=\"https://youmo-ime/layout/1\""
        for (more in listOf("", """<include src="none"/>""")) {
            val not = own("""$head id="u-a" based-on="qwerty" name="我的" family="letters"><meta min-app="99.0.0"/><row><key id="a" kind="letter"/></row>$more</keyboard>""")
            assertTrue(not.findings.isNotEmpty())
            val refused = not.refused!!
            assertEquals(listOf("我的", "letters", 1), refused.layout.run { listOf(name, family, parts.filterIsInstance<Row>().size) })
        }
        assertEquals(null, own(head).refused)
    }

    @Test
    fun aFileTooLargeIsRefusedBeforeItIsCopied() {
        val answer = SceneFiles.rasterHeader(ByteArray((32 shl 20) + 1))
        assertTrue((answer as Answer.Broken).why.contains("over"))
        assertTrue(SceneFiles.iconRead("a".repeat((8 shl 20) + 1)) is Answer.Broken)
        assertTrue(SceneFiles.rasterHeader(ByteArray(32 shl 20)) is Answer.Of)
    }

    @Test
    fun anAnimatedPictureIsNoLookOf30() {
        val picture = generateSequence(0) { it + 1 }.firstNotNullOf { RandomLooks.look(Random(it)).takeIf { l -> l.picture != null } }
        val animated = picture.copy(picture = picture.picture!!.copy(animated = true))
        assertTrue(SceneFiles.lookXml(ThemeLookFile("a", false, animated)) is Answer.Broken)
    }

    @Test
    fun askedFromManyThreadsOfSmallStacks() {
        val failed = java.util.concurrent.ConcurrentLinkedQueue<String>()
        val threads = List(4) { t ->
            Thread(null, {
                repeat(20) { i ->
                    val text = UserFiles.layouts[(t * 20 + i) % UserFiles.layouts.size]
                    val answers = listOf(SceneFiles.layoutRead(text), SceneFiles.layoutCheck(text, "0.8.1"), SceneFiles.layoutCells(text))
                    if (answers.any { it !is Answer.Of }) failed += dump(answers)
                }
            }, "small", 512L shl 10).apply { start() }
        }
        threads.forEach { it.join() }
        assertTrue(failed.joinToString(), failed.isEmpty())
    }
}
