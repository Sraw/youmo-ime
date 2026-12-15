/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import org.fcitx.fcitx5.android.engine.data.CharLevelsBuilder
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.stroke.StrokeShape
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.nio.ByteBuffer
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class CharInfoCommandTest {

    @get:Rule
    val tmp = TemporaryFolder()

    @Before
    fun aTableOfThree() {
        tableSize = 3
    }

    @After
    fun theTableAgain() {
        tableSize = CharLevelsBuilder.TABLE
    }

    private fun file(name: String, text: String) = tmp.newFile(name).apply { writeText(text.trimIndent()) }.path

    private fun run(vararg args: String): Triple<Int, String, String> {
        val out = StringBuilder()
        val err = StringBuilder()
        return Triple(runCli(arrayOf(*args), out, err), out.toString(), err.toString())
    }

    // a pinyin.data whose characters' readings are kMandarin's: 你 好 江, not 乾
    private fun charInfoInputs(
        orders: String = "# 字  shapes\n好\tPD P H HP SG H\n江\tD D T H S H\n你\tP S P HG SG P D\n",
        strokes: String = "乾\thhsszhpnhhz\n",
    ): Array<String> {
        val pinyin = tmp.root.resolve("pinyin.data").path
        val dict = file("dict.txt", "你\tni\t0\n好\thao\t0\n江\tjiang\t0\n")
        val unihan = file("kMandarin.txt", "U+4F60: nǐ  # 你\nU+597D: hǎo  # 好\nU+6C5F: jiāng  # 江\n")
        assertEquals(0, run("pinyin", "-o", pinyin, "--lm", file("lm.arpa", ReadersTest.TINY_ARPA), "--char-tones", unihan, dict).first)
        val zip = tmp.root.resolve("Unihan.zip")
        ZipOutputStream(zip.outputStream()).use { z ->
            z.putNextEntry(ZipEntry("Unihan_IRGSources.txt"))
            val rs = "U+4F60\tkRSUnicode\t9.5\nU+4F60\tkTotalStrokes\t7\nU+597D\tkRSUnicode\t38.3\nU+597D\tkTotalStrokes\t6\n" +
                "U+6C5F\tkRSUnicode\t85.3\nU+6C5F\tkTotalStrokes\t6\nU+4E7E\tkRSUnicode\t5.10\n"
            z.write(rs.toByteArray())
            z.closeEntry()
            // the 通用规范汉字表 these three are, for the cover's check
            z.putNextEntry(ZipEntry("Unihan_OtherMappings.txt"))
            z.write("U+4F60\tkTGH\t2013:1\nU+597D\tkTGH\t2013:2\nU+6C5F\tkTGH\t2013:3\n".toByteArray())
            z.closeEntry()
        }
        return arrayOf(
            "--unihan", zip.path,
            "--radicals", file("CJKRadicals.txt", "5; 2F04; 4E59\n9; 2F08; 4EBA\n38; 2F25; 5973\n85; 2F54; 6C34\n"),
            "--chaizi", file("chaizi-jt.txt", "你\t人 尔\t亻 尔\n好\t女 子\n江\t水 工\t氵 工\n"),
            "--strokes", file("stroke.dict.yaml", "---\nname: stroke\n...\n\n$strokes"),
            "--orders", file("stroke-order.tsv", orders),
            "--pinyin", pinyin,
        )
    }

    @Test
    fun charInfoIsCompiledAndCoversTheCharactersHandwritingKnows() {
        val output = tmp.root.resolve("charinfo.data")
        val (code, out, err) = run("charinfo", "-o", output.path, *charInfoInputs(), "--cover", file("chars.txt", "你好江，a"))
        assertEquals(err, 0, code)
        assertTrue(out, out.contains("charinfo: 4 characters, 3 of them taken apart"))
        assertTrue(out, out.contains("parts 3 (100.0%)"))
        assertTrue(out, out.contains("the mainland's stroke order 3 (100.0%)"))
        val info = CharInfo.load(ByteBuffer.wrap(output.readBytes()))
        // each stroke's shape, as written: 尔's 横钩
        assertEquals(CharInfo.Entry("亻", 7, listOf("亻", "尔"), StrokeShape.parse("P S P HG SG P D")), info.of('你'.code))
        // strokes from rime-stroke's order where Unihan counts none
        assertEquals(CharInfo.Entry("乙", 11, null), info.of('乾'.code))
    }

    @Test
    fun tooFewCharactersWithTheMainlandsStrokeOrderFailTheBuildAndLeaveTheFileThere() {
        // the cover checked before the file is written
        val output = tmp.root.resolve("charinfo.data").apply { writeText("before") }
        val (code, _, err) = run("charinfo", "-o", output.path, *charInfoInputs("你\tP S P HG SG P D\n"), "--cover", file("chars.txt", "你好江"))
        assertEquals(1, code)
        assertTrue(err, err.contains("2 characters without the mainland's stroke order") && err.contains("好江"))
        assertEquals("before", output.readText())
    }

    @Test
    fun aCoverLackingACharacterOfTheTableFailsTheBuild() {
        val output = tmp.root.resolve("charinfo.data")
        val (code, out, err) = run("charinfo", "-o", output.path, *charInfoInputs(), "--cover", file("chars.txt", "你好"))
        assertEquals(1, code)
        assertTrue(out, out.contains("of the 通用规范汉字表's 3: 2 in chars.txt"))
        assertTrue(err, err.contains("1 characters of the 通用规范汉字表 (Unihan kTGH) missing: 江"))
    }

    @Test
    fun aShortTableFailsTheBuild() {
        tableSize = 4
        val (code, _, err) = run("charinfo", "-o", tmp.root.resolve("charinfo.data").path, *charInfoInputs(), "--cover", file("chars.txt", "你好江"))
        assertEquals(1, code)
        assertTrue(err, err.contains("kTGH has 3 characters, not 4"))
    }

    @Test
    fun aCoverFailsBelowItsShareOrOverItsMostMissing() {
        assertEquals("within both", false, coverFails(400, 8397, 0.94, 470))
        // a share of 8,397 passes 500 missing: the count catches the older characters' few points
        assertEquals("the share kept, too many missing", true, coverFails(500, 8397, 0.94, 470))
        assertEquals("below the share", true, coverFails(6, 100, 0.95, 470))
        assertEquals("no most: the share alone", false, coverFails(500, 8397, 0.94, Int.MAX_VALUE))
        assertEquals("exactly the most missing passes", false, coverFails(470, 8397, 0.94, 470))
        assertEquals("exactly the share passes", false, coverFails(25, 100, 0.75, 470))
    }

    @Test
    fun aCoverWithNoCharactersFailsTheBuild() {
        // every share 0/0, NaN, passed every floor
        val output = tmp.root.resolve("charinfo.data")
        val (code, _, err) = run("charinfo", "-o", output.path, *charInfoInputs(), "--cover", file("chars.txt", "a，b"))
        assertEquals(1, code)
        assertTrue(err, err.contains("no Han characters to check"))
    }

    @Test
    fun anOrderUnlikeUnihansCountFailsTheBuild() {
        val output = tmp.root.resolve("charinfo.data")
        val (code, _, err) = run("charinfo", "-o", output.path, *charInfoInputs("好\tPD P H HP SG H\n你\tP S P HG SG P\n"))
        assertEquals(1, code)
        assertTrue(err, err.contains("stroke-order.tsv:2") && err.contains("你 6 strokes, Unihan 7"))
    }

    @Test
    fun anOrderNoneOfRimeStrokesFailsTheBuildAndLeavesTheFileThere() {
        val output = tmp.root.resolve("charinfo.data").apply { writeText("before") }
        val (code, _, err) = run("charinfo", "-o", output.path, *charInfoInputs("江\tD D T H S H\n", "江\tnnhhsz\n"))
        assertEquals(1, code)
        assertTrue(err, err.contains("江 丶丶一一丨一, rime-stroke 丶丶一一丨乛, with no note why"))
        assertEquals("before", output.readText())
    }

    @Test
    fun anOrderWithANoteWhyIsTaken() {
        val output = tmp.root.resolve("charinfo.data")
        assertEquals(0, run("charinfo", "-o", output.path, *charInfoInputs("江\tD D T H S H\tthe mainland's 竖 a 丨\n", "江\tnnhhsz\n")).first)
    }

    @Test
    fun aCharacterHandwritingKnowsWithoutAReadingFailsTheBuild() {
        val output = tmp.root.resolve("charinfo.data")
        val (code, _, err) = run("charinfo", "-o", output.path, *charInfoInputs(), "--cover", file("chars.txt", "你乾"))
        assertEquals(1, code)
        assertTrue(err, err.contains("1 characters without readings") && err.contains("乾"))
    }
}
