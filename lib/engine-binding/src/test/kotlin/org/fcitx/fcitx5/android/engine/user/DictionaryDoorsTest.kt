/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.data.EngineTestData
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.rs.TestFiles
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.io.IOException
import java.util.concurrent.CancellationException

/** Imported dictionaries over the binding: what crosses, what throws, what stops one. The formats are Rust's tests'. */
class DictionaryDoorsTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val dest get() = File(folder.root, "merged.ymd")

    private val base by lazy {
        DictionaryCompiler.base(TestFiles.region(folder.newFile().apply { writeBytes(EngineTestData.bytes(EngineTestData.WORDS)) }))
    }

    private fun compile(vararg sources: Pair<String, Sequence<String>>, base: PinyinBase? = null, progress: (DictionaryCompiler.Stage, Float) -> Unit = { _, _ -> }) =
        DictionaryCompiler.compile(sources.toList(), dest, "stamp", base, if (base == null) "" else "words", progress)

    @Test
    fun sourcesAreMergedTheBasesWordsApartAndTheHeaderReadBack() {
        val stages = LinkedHashSet<DictionaryCompiler.Stage>()
        val made = compile("a" to sequenceOf("你好 ni'hao 0", "泥好 ni'hao 0", "not a line"), "b" to sequenceOf("泥好 ni'hao 0", "号 hao 0"), base = base) { s, share ->
            stages += s
            assertTrue("$share", share in 0f..1f)
        }
        assertEquals(DictionaryCompiler.Stage.entries, stages.toList())
        assertEquals(listOf(3, 2, 1), listOf(made.words, made.inBase, made.unread))
        val there = DictionaryCompiler.open(dest)
        assertEquals("stamp" to "words", there.stamp to there.base)
        assertEquals(mapOf("a" to 2, "b" to 2), DictionaryCompiler.sourceWords(dest))
        assertEquals(DictionaryCompiler.version, DictionaryCompiler.versionOf(dest))
    }

    @Test
    fun aThrowWhileReadingOrMergingStopsItAndLeavesTheFileThere() {
        compile("a" to sequenceOf("你好 ni'hao 0"))
        val before = dest.readBytes()
        for (stage in DictionaryCompiler.Stage.entries) {
            val thrown = assertThrows("$stage", CancellationException::class.java) {
                compile("b" to sequenceOf("泥号 ni'hao 0", "拟好 ni'hao 0")) { s, _ -> if (s == stage) throw CancellationException("stop") }
            }
            assertEquals("stop", thrown.message)
        }
        assertThrows(IOException::class.java) { compile("b" to sequence { throw IOException("a damaged gzip") }) }
        assertTrue(before.contentEquals(dest.readBytes()))
        assertEquals(listOf(dest.name), folder.root.list()!!.filter { "merged" in it })
    }

    @Test
    fun aFileThatIsNoDictionaryIsAnIOException() {
        assertThrows(IOException::class.java) { DictionaryCompiler.open(dest) }
        dest.writeText("nothing of the engine's")
        assertThrows(IOException::class.java) { DictionaryCompiler.open(dest) }
        assertNull(DictionaryCompiler.versionOf(dest))
        assertEquals(emptyMap<String, Int>(), DictionaryCompiler.sourceWords(dest))
        compile("a" to sequenceOf("你好 ni'hao 0"))
        dest.writeBytes(dest.readBytes().also { it[it.size - 1] = (it[it.size - 1] + 1).toByte() })
        assertThrows(IOException::class.java) { DictionaryCompiler.open(dest) }
    }

    @Test
    fun aTextIsAnalysedIntoItsLinesBareWordsByTheGuess() {
        val text = folder.newFile().apply { writeText("你好\t100\n大雨\t50\n未知\t2\n") }
        val lines = folder.newFile()
        val asked = ArrayList<String>()
        val read = DictionaryFormat.analyse(text, lines, base, { texts -> asked += texts; texts.associateWith { if (it == "你好") "ni'hao" else null } }) {}
        assertTrue("$read", read is DictionaryFormat.Detected)
        assertEquals(listOf("你好", "大雨", "未知"), asked)
        assertEquals("你好", lines.readLines().single().substringBefore(' '))
        // a guess that fails leaves its words without a reading, one cancelled stops it
        assertEquals(0, (DictionaryFormat.analyse(text, lines, base, { error("no engine") }) {} as DictionaryFormat.Detected).guessed)
        assertThrows(CancellationException::class.java) { DictionaryFormat.analyse(text, lines, base, { throw CancellationException() }) {} }
        assertThrows(CancellationException::class.java) { DictionaryFormat.analyse(text, lines, base, null) { throw CancellationException() } }
        assertThrows(IOException::class.java) { DictionaryFormat.analyse(File(folder.root, "none"), lines, base, null) {} }
    }

    @Test
    fun otherProgramsFilesDamagedAreToldApartFromOnesNotRead() {
        val out = folder.newFile()
        val damaged = folder.newFile().apply { writeBytes(ByteArray(64) { 7 }) }
        assertThrows(DataFormatException::class.java) { ImportedText.libimeAsDictionary(damaged, out) }
        assertThrows(IOException::class.java) { ImportedText.libimeAsDictionary(File(folder.root, "none"), out) }
        assertThrows(IOException::class.java) { ImportedText.scelLines(ByteArray(64) { 7 }) }
    }

    @Test
    fun aWordTypedInByHandIsReadAsItsSyllables() {
        assertEquals("ni'hao", ImportedText.typedPinyin("你好", "nihao"))
        assertEquals("lv", ImportedText.typedPinyin("绿", "lü"))
        assertNull(ImportedText.typedPinyin("你好", "ni"))
        assertFalse(ImportedText.isLearningBackup("你好".toByteArray()))
        assertTrue(ImportedText.isLearningBackup("FXLB".toByteArray() + byteArrayOf(0, 0, 0, 1)))
    }

    @Test
    fun aCommonWordKeepsItsPinyinAndKeys() {
        val word = CommonWords.parse("").let { CommonWords.Word("你好", CommonWords.syllables("你好", "nihao")!!, listOf("您好")) }
        assertEquals("ni'hao", word.pinyin)
        assertTrue(CommonWords.keys(word).any { (_, key) -> key == "nihao" })
    }
}
