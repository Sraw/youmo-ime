/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.zip.GZIPInputStream
import java.util.zip.GZIPOutputStream

class MainTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private fun file(name: String, text: String) = tmp.newFile(name).apply { writeText(text.trimIndent()) }.path

    private fun run(vararg args: String): Triple<Int, String, String> {
        val out = StringBuilder()
        val err = StringBuilder()
        return Triple(runCli(arrayOf(*args), out, err), out.toString(), err.toString())
    }

    @Test
    fun cleanTakesAWiderSketchForMoreCrawls() {
        val shard = tmp.root.resolve("CC-MAIN-2026-39-0-1.parquet")
        val prose = "这是一段足够长的中文句子，用来测试清洗之后页面仍然留下。".repeat(10)
        WebText.write(shard, listOf(WebText.Page("https://a/", prose, "")))
        val out = tmp.root.resolve("clean").path
        assertEquals(0, run("clean", "-o", out, "--sketch-bits", "20", shard.path).first)
        var kept = 0
        WebText.pages(File(out, shard.name)) { kept++ }
        assertEquals(1, kept)
        // past what an array holds, or a bad value
        assertEquals(2, run("clean", "-o", out, "--sketch-bits", "31", shard.path).first)
        assertEquals(2, run("clean", "-o", out, "--sketch-bits", "x", shard.path).first)
        // into the shards' own directory: each cleaned one would replace its raw one
        val written = shard.lastModified()
        val (inPlace, _, inPlaceErr) = run("clean", "-o", tmp.root.path, shard.path)
        assertEquals(1, inPlace)
        assertTrue(inPlaceErr, inPlaceErr.contains("holds the shards"))
        assertEquals(written, shard.lastModified())
    }

    @Test
    fun aModelIsMixedWithChat() {
        val lm = file("lm.arpa", ReadersTest.TINY_ARPA)
        val chat = tmp.root.resolve("chat.jsonl.gz")
        GZIPOutputStream(chat.outputStream()).bufferedWriter().use {
            it.write("[\"你 好\", \"好 好\"]\n\n[\"你 x 好 你\"]\n")
        }
        val mixed = tmp.root.resolve("mixed.arpa").path
        val (code, out, err) = run("mix", "-o", mixed, "--lm", lm, "--weight", "0.5", "--cutoffs", "1,1", chat.path)
        assertEquals(err, 0, code)
        assertTrue(out, out.contains("model: 3 / 1 / 1 n-grams"))
        // each line its own start, split at the x: 你 好 | 好 好 | 你 | 好 你
        assertTrue(out, out.contains("chat: 2 documents, 7 words, 5 bigrams, 3 trigrams"))
        // the model's 你 好 and the chat's 好 好 and 好 你; the chat's trigrams all begin at a start
        assertTrue(out, out.contains("mixed: 3 / 3 / 1 n-grams"))

        // a pack's word joins the vocabulary, so the chat is split into it and its n-grams counted
        val pack = file("new.words", "# youmo words 1\n# layer: new\n你好\tni'hao\t-0.5\n你\tni\t-3.0\n")
        val (packed, packedOut, packedErr) = run("mix", "-o", mixed, "--lm", lm, "--weight", "0.5", "--cutoffs", "1,1", pack, chat.path)
        assertEquals(packedErr, 0, packed)
        assertTrue(packedOut, packedOut.contains("packs: 2 words, 1 of them new to the model"))
        // 你好 | 好 好 | 你 | 好 你: 你好 now one word
        assertTrue(packedOut, packedOut.contains("chat: 2 documents, 6 words"))
        assertTrue(File(mixed).readText().contains("\t你好\t"))

        // a field that is no number is not left out: 2,x,3 is no 2,3
        val cutoffs = listOf("2", "3,2", "2,x,3", "1,1,").map { listOf("--cutoffs", it) }
        for (bad in cutoffs + listOf(listOf("--weight", "2"), listOf("--weight"))) {
            assertEquals(bad.toString(), 2, run(*(listOf("mix", "-o", mixed, "--lm", lm, chat.path) + bad).toTypedArray()).first)
        }
    }

    @Test
    fun theChatLikePagesAreWrittenForTheEvalSetTools() {
        val shard = tmp.root.resolve("s.parquet")
        val chat = WebText.Page("https://a.example.com/1", "你们去哪儿吃饭啊？\n我还没吃呢，一起吧！好啊哈哈", "")
        // not a particle in it
        val news = WebText.Page("https://b.example.com/2", "今年一季度我国工业经济增势良好，新产业持续发力。", "")
        WebText.write(shard, listOf(chat, news))
        val output = tmp.root.resolve("chat.jsonl.gz")
        val (code, out, err) = run("text", "-o", output.path, shard.path)
        assertEquals(err, 0, code)
        assertEquals("text: 1 pages\n", out)
        val lines = GZIPInputStream(output.inputStream()).bufferedReader().use { it.readLines() }
        assertEquals(listOf(listOf("你们去哪儿吃饭啊？", "我还没吃呢，一起吧！好啊哈哈")), lines.map(JsonStrings::parse))
    }

    @Test
    fun aPackOfAnotherKindIsRefusedWhereItIsWrong() {
        assertEquals(listOf("搭子" to -5.6f.toDouble()), packWords(sequenceOf("# youmo words 1", "# layer: new", "", "搭子\tda'zi\t-5.6"), "p"))
        for ((lines, at) in listOf(listOf("搭子\tda'zi\t-5.6") to 1, listOf("# youmo words 1", "搭子\tda'zi") to 2, listOf("# youmo words 1", "搭子\tda'zi\t1.0") to 2)) {
            assertEquals(at, assertThrows(SourceException::class.java) { packWords(lines.asSequence(), "p") }.line)
        }
    }

    @Test
    fun examplesAreAsManyAWordAsAskedFor() {
        val shard = tmp.root.resolve("s.parquet")
        WebText.write(shard, listOf(WebText.Page("https://a/", "你们都是吗喽吧。今天又是吗喽的一天。", "")))
        val list = file("words.txt", "吗喽\n")
        val output = tmp.root.resolve("out.tsv")
        assertEquals(0, run("examples", "-o", output.path, "--only", list, "--per-word", "1", shard.path).first)
        assertEquals("吗喽\t你们都是吗喽吧。\n", output.readText())
        assertEquals(2, run("examples", "-o", output.path, "--only", list, "--per-word", "0", shard.path).first)
    }

    @Test
    fun aCrawlsFilesAreShardsAndARunGoesOnWhereItStopped() {
        // a page a WET file, in a directory laid out as CommonCrawl; shards of a hundred files are CommonCrawlTest's
        val base = tmp.newFolder("cc")
        val names = (0 until 3).map { "crawl-data/CC-TEST/segments/1/wet/$it.warc.wet.gz" }
        for (name in names) File(base, name).apply { parentFile.mkdirs() }.writeBytes(wet("https://a.example.com/$name"))
        File(base, "crawl-data/CC-TEST/wet.paths.gz").outputStream().use { stream ->
            GZIPOutputStream(stream).use { it.write(names.joinToString("\n", postfix = "\n").toByteArray()) }
        }
        val out = tmp.root.resolve("raw").path
        val crawl = arrayOf("cc", "-o", out, "--crawl", "CC-TEST", "--base", base.path)
        val (code, log, err) = run(*crawl, "--files", "2")
        assertEquals(err, 0, code)
        assertEquals("CC-TEST-00000-00002.parquet: 2 files, 2 pages, 128 Han characters\n", log)
        // again: the shard kept; a file more: the shorter one not taken for the longer
        assertEquals("CC-TEST-00000-00002.parquet: there already\n", run(*crawl, "--files", "2").second)
        val (more, moreLog, _) = run(*crawl, "--files", "3")
        assertEquals(0, more)
        assertEquals("CC-TEST-00000-00003.parquet: 3 files, 3 pages, 192 Han characters\n", moreLog)
        assertEquals(listOf("CC-TEST-00000-00002.parquet", "CC-TEST-00000-00003.parquet"), File(out).list()!!.sorted())
        // past the crawl's files
        assertEquals(1, run(*crawl, "--from", "2", "--files", "2").first)
        // a first file before the first, no files, how many not said
        for (bad in listOf(arrayOf("--from", "-1", "--files", "1"), arrayOf("--files", "0"), arrayOf("--from", "1"))) {
            assertEquals(bad.toList().toString(), 2, run(*crawl, *bad).first)
        }
    }

    /** A WET file of one page of [url], a WARC record in a gzip member of its own (CommonCrawlTest). */
    private fun wet(url: String): ByteArray {
        val text = "今天天气很好我们一起去公园散步吧".repeat(4).toByteArray()
        val headers = "WARC/1.0\r\nWARC-Type: conversion\r\nWARC-Target-URI: $url\r\nWARC-Identified-Content-Language: zho\r\n" +
            "Content-Length: ${text.size}\r\n\r\n"
        return ByteArrayOutputStream().also { bytes -> GZIPOutputStream(bytes).use { it.write(headers.toByteArray() + text) } }.toByteArray()
    }

    @Test
    fun anEnglishModelIsPruned() {
        val lm = file("english.arpa", ENGLISH_ARPA)
        // <s> I is worth 0.51 nats to its context: past 0.1 once a sentence's start is as likely as 0.9, not at the default
        val pruned = tmp.root.resolve("pruned.arpa").path
        val (pruneCode, pruneOut, pruneErr) = run("prune", "-o", pruned, "--lm", lm, "--threshold", "0.1")
        assertEquals(pruneErr, 0, pruneCode)
        assertTrue(pruneOut, pruneOut.contains("pruned: 4 / 0 / 0 n-grams"))
        val (startCode, startOut, startErr) = run("prune", "-o", pruned, "--lm", lm, "--threshold", "0.1", "--start-prob", "0.9")
        assertEquals(startErr, 0, startCode)
        assertTrue(startOut, startOut.contains("pruned: 4 / 1 / 0 n-grams"))
        // a likelihood of none or all, or no number
        for (bad in listOf("0", "1", "x")) {
            assertEquals(bad, 2, run("prune", "-o", pruned, "--lm", lm, "--threshold", "0.1", "--start-prob", bad).first)
        }
        val (noStart, _, noStartErr) = run("prune", "-o", pruned, "--lm", file("lm.arpa", ReadersTest.TINY_ARPA), "--threshold", "0.1")
        assertEquals(1, noStart)
        assertTrue(noStartErr, noStartErr.contains("no <s>"))
    }

    @Test
    fun anEnglishModelIsCountedFromThePagesTheirSlipsLeftOut() {
        // the 300 times as common as teh, an edit from it: teh is a slip of the, unless a dictionary has it
        val shard = tmp.root.resolve("en.parquet")
        val text = "the ".repeat(300) + "teh cat sat on the mat. I'll go home. You and I are here."
        WebText.write(shard, listOf(WebText.Page("https://a.example.com/", text, "")))
        val lm = tmp.root.resolve("en.arpa").path
        val (code, out, err) = run("english-lm", "-o", lm, "--cutoffs", "1,1", shard.path)
        assertEquals(err, 0, code)
        assertTrue(out, out.contains(" words, 1 slips"))
        assertEquals(listOf("teh\tthe"), File("$lm.slips").readLines())
        val known = tmp.root.resolve("en_dict.fscd").apply { writeBytes(fscd("teh", "cat")) }
        val (knownCode, knownOut, knownErr) = run("english-lm", "-o", lm, "--known", known.path, "--cutoffs", "1,1", shard.path)
        assertEquals(knownErr, 0, knownCode)
        assertTrue(knownOut, knownOut.contains(" words, 0 slips"))
        val words = File(lm).useLines { lines -> lines.mapNotNull { it.split('\t').getOrNull(1) }.toList() }
        assertTrue(words.toString(), "teh" in words && "I'll" in words)
    }

    @Test
    fun aSpellDictionarysWordsAreReadAsFarAsItHoldsThem() {
        assertEquals(listOf("teh", "don't"), spellWords(fscd("teh", "don't")))
        // a broken count, past what the file holds or below nothing: its words, no list made room for so many
        assertEquals(listOf("teh", "don't"), spellWords(fscd("teh", "don't", count = Int.MAX_VALUE)))
        assertEquals(emptyList<String>(), spellWords(fscd("teh", count = -1)))
        // the last word without its 0
        val whole = fscd("teh", "cat")
        assertEquals(listOf("teh", "cat"), spellWords(whole.copyOf(whole.size - 1)))
        assertThrows(IllegalArgumentException::class.java) { spellWords("FSCD0001".toByteArray() + ByteArray(Int.SIZE_BYTES)) }
    }

    /** fcitx's spell dictionary (`en_dict.fscd`) of [words], each of weight 1, saying it has [count]. */
    private fun fscd(vararg words: String, count: Int = words.size): ByteArray {
        val encoded = words.map { it.toByteArray() }
        val magic = "FSCD0000".toByteArray(Charsets.US_ASCII)
        val b = ByteBuffer.allocate(magic.size + Int.SIZE_BYTES + encoded.sumOf { Short.SIZE_BYTES + it.size + 1 }).order(ByteOrder.LITTLE_ENDIAN)
        b.put(magic).putInt(count)
        for (word in encoded) b.putShort(1.toShort()).put(word).put(0.toByte())
        return b.array()
    }

    @Test
    fun badArgumentsPrintUsage() {
        listOf(
            emptyArray<String>(),
            arrayOf("mix", "-o", "x", "c.gz"),
            arrayOf("mix", "--lm", "lm.arpa", "c.gz"),
            arrayOf("prune", "-o", "x", "--lm", "lm.arpa", "--threshold", "1", "in"),
            arrayOf("frobnicate", "x"),
            // a flag the command does not take, or none does: no input either, though one of many would take it and its value for two
            arrayOf("mix", "-o", "x", "--lm", "lm.arpa", "--threshold", "1", "c.gz"),
            arrayOf("clean", "-o", tmp.root.resolve("out").path, "--sketchbits", "12", "s.parquet"),
            // a value that is a flag, a flag twice
            arrayOf("mix", "-o", "--lm", "lm.arpa", "c.gz"),
            arrayOf("mix", "-o", "x", "-o", "y", "--lm", "lm.arpa", "c.gz"),
            arrayOf("words", "-o", "c.tsv", "s.parquet"),
        ).forEach { args ->
            val (code, _, err) = run(*args)
            assertEquals(args.toList().toString(), 2, code)
            assertEquals(USAGE + "\n", err)
        }
    }

    private companion object {
        // as KenLM writes one: <s>, never predicted, at -99
        const val ENGLISH_ARPA = "\\data\\\nngram 1=4\nngram 2=2\nngram 3=1\n\n" +
            "\\1-grams:\n-5.0\t<unk>\n-99\t<s>\t-0.3\n-1.0\tI\t-0.2\n-1.2\tam\n\n" +
            "\\2-grams:\n-0.3\t<s> I\t-0.1\n-0.4\tI am\n\n" +
            "\\3-grams:\n-0.2\t<s> I am\n\n\\end\\\n"
    }
}
