/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.SourceException
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.nio.ByteBuffer

class Wubi98Test {

    @get:Rule
    val tmp = TemporaryFolder()

    // as 98wubi-tables saves it: UTF-16LE, a BOM, CRLF, a blank last line
    private fun utf16(text: String, bom: ByteArray = byteArrayOf(0xff.toByte(), 0xfe.toByte())) = bom + text.toByteArray(Charsets.UTF_16LE)

    private val source = "工\ta\r\n年\ttgj\r\n年\ttgjh\r\n我\ttrny\r\n们\twun\r\n中\tk\r\n中\tkhk\r\n国\tlgy\r\n\r\n"

    @Test
    fun theTableKeepsItsOrderUnderWbxsHeader() {
        val out = StringBuilder()
        assertEquals(8, Wubi98.convert(utf16(source), "t.txt", null, out))
        val lines = out.lines()
        assertEquals(";fcitx 版本 0x03 码表文件", lines[0])
        assertTrue(lines.containsAll(listOf("键码=abcdefghijklmnopqrstuvwxy", "码长=4", "拼音长度=4", "e2=p11+p12+p21+p22", "e3=p11+p21+p31+p32", "a4=p11+p21+p31+n11")))
        val data = lines.dropWhile { it != "[数据]" }.drop(1).filter { it.isNotEmpty() }
        assertEquals(listOf("a 工", "tgj 年", "tgjh 年", "trny 我", "wun 们", "k 中", "khk 中", "lgy 国"), data)
    }

    @Test
    fun wbpysPinyinEntriesFollowAndTheHeaderIsItsOwn() {
        val wbpy = sequenceOf(";fcitx 版本 0x03 码表文件", "拼音=@", "[数据]", "a 工", "@a 阿", "@nian 年")
        val out = StringBuilder()
        Wubi98.convert(utf16(source), "t.txt", wbpy, out)
        val lines = out.lines().filter { it.isNotEmpty() }
        assertTrue("拼音长度=12" in lines)
        assertEquals(listOf("lgy 国", "@a 阿", "@nian 年"), lines.takeLast(3))
    }

    @Test
    fun aBadLineIsToldByItsNumber() {
        val e = assertThrows(SourceException::class.java) { Wubi98.convert(utf16("工\ta\r\n年\ttgz\r\n"), "t.txt", null, StringBuilder()) }
        assertEquals(2, e.line)
        assertThrows(SourceException::class.java) { Wubi98.convert(utf16("工 a\r\n"), "t.txt", null, StringBuilder()) }
        // no BOM: the byte order would be a guess
        assertThrows(SourceException::class.java) { Wubi98.convert(utf16(source, byteArrayOf()), "t.txt", null, StringBuilder()) }
        // big-endian with its BOM reads too
        val be = byteArrayOf(0xfe.toByte(), 0xff.toByte()) + source.toByteArray(Charsets.UTF_16BE)
        assertEquals(8, Wubi98.convert(be, "t.txt", null, StringBuilder()))
    }

    @Test
    fun convertedThenCompiledItTypesBy98sCodesAndCodesWordsByTheRules() {
        val input = tmp.root.resolve("98.txt").apply { writeBytes(utf16(source)) }.path
        val text = tmp.root.resolve("wbx98.txt").path
        val output = tmp.root.resolve("wbx98.data").path
        val out = StringBuilder()
        assertEquals(0, runCli(arrayOf("wubi98", "-o", text, input), out, StringBuilder()))
        assertTrue(out.toString(), "8 entries" in out)
        assertEquals(0, runCli(arrayOf("table", "-o", output, text), StringBuilder(), StringBuilder()))
        val dictionary = TableDictionary(CodeTable.load(ByteBuffer.wrap(File(output).readBytes())))
        assertTrue(dictionary.contains("tgj", "年"))
        assertTrue(dictionary.contains("trny", "我"))
        // e2 = p11 p12 p21 p22 of the characters' full codes (中 khk, 国 lgy), as for 86
        assertEquals("khlg", dictionary.encode("中国"))
        assertEquals("trwu", dictionary.encode("我们"))
    }
}
