/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFile
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.user.DictionaryCompiler
import org.fcitx.fcitx5.android.engine.user.DictionaryFile
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.file.Files
import java.util.concurrent.Executor

/**
 * A damaged data file on both engines (G11): a table's, English's, the merged dictionary's cut short, the same door
 * throws the same class (what the app's latch and notice go by, EngineBridge.unloadable), the same errors are told,
 * and what still types answers alike.
 */
class DataFaultParityTest {
    private val roots = System.getProperty("uat.assets")!!.split(File.pathSeparator).map(::File)
    private val dir = Files.createTempDirectory("faults").toFile()

    @After
    fun cleanUp() {
        dir.deleteRecursively()
    }

    private fun asset(path: String) = roots.map { File(it, path) }.first { it.isFile }

    // [path]'s file cut to [keep] of its length
    private fun cut(path: String, keep: Double): File =
        File(dir, path.replace('/', '_')).apply { writeBytes(asset(path).readBytes().let { it.copyOf((it.size * keep).toInt()) }) }

    private class Both(val kotlin: Engines, val rust: RustEngines, val kotlinErrors: List<IOException>, val rustErrors: List<IOException>)

    private fun engines(files: Map<String, File>, dictionary: File? = null): Both {
        val inPlace = Executor { it.run() }
        val ke = ArrayList<IOException>()
        val re = ArrayList<IOException>()
        fun additions() = Engines.Additions(
            phrases = "", dictionaries = "", savePhrases = {}, commonWords = "", saveCommonWords = {}, rareChars = "",
            dictionary = { dictionary?.let { DictionaryFile.open(JvmFile(it)) } },
        )
        val kotlin = Engines(
            { path -> files[path]?.let { ByteBuffer.wrap(it.readBytes()) } ?: UatEngines.data(path) },
            JvmFiles(File(dir, "k-${System.nanoTime()}").apply { mkdirs() }), onError = { ke += it }, additions = ::additions,
            warmUps = inPlace, contextReads = inPlace, background = inPlace, offHostThread = null,
        )
        val rust = RustEngines(
            RustEngines.Parts(
                open = { path -> RustUatEngines.opened(roots, files[path]?.path ?: path) },
                userDir = File(dir, "r-${System.nanoTime()}").apply { mkdirs() }, onError = { re += it },
                additions = { RustEngines.Added(additions(), dictionary, null) }, background = false,
            ),
        )
        for (e in listOf<EngineDoors>(kotlin, rust)) e.settings = UatEngines.BASELINE
        return Both(kotlin, rust, ke, re)
    }

    private fun EngineDoors.typed(im: String, keys: String): String = runCatching {
        make(im)
        keys.forEach { onEvent(im, EngineEvent.CHAR, it.code) }
        candidates(im, 0, 5).joinToString { it.text }
    }.fold({ it }, { "threw ${it.javaClass.name}" })

    private fun alike(e: Both, im: String, keys: String): String {
        val k = e.kotlin.typed(im, keys)
        assertEquals("$im $keys", k, e.rust.typed(im, keys))
        return k
    }

    // Rust's closed and waited for whatever Kotlin's close threw: no Rust thread left to the next row
    private fun close(e: Both) {
        val kotlins = runCatching { e.kotlin.close() }.exceptionOrNull()
        runCatching {
            e.rust.close()
            assertTrue(e.rust.awaitWrites(30_000))
            assertEquals(0, e.rust.panics)
        }.exceptionOrNull()?.let { rusts ->
            kotlins?.let(rusts::addSuppressed)
            throw rusts
        }
        kotlins?.let { throw it }
    }

    // a row per cut, run whatever an earlier one did; its engines closed even when it fails, so no engine or Rust
    // thread is left to the next row or test
    private fun byKeep(keeps: List<Double>, make: (Double) -> Both, row: (Double, Both) -> Unit) = assertRows(
        *keeps.map { keep ->
            "kept $keep" to fun() {
                val e = make(keep)
                val failed = runCatching { row(keep, e) }.exceptionOrNull()
                val closing = runCatching { close(e) }.exceptionOrNull()
                // the row's failure first, a close that failed too (writes past the wait, a panic) said with it
                failed?.let { f ->
                    closing?.let(f::addSuppressed)
                    throw f
                }
                closing?.let { throw it }
            }
        }.toTypedArray(),
    )

    @Test
    fun aTableCutShortThrowsAsKotlinsAndPinyinStillTypes() {
        val wbx = "${InputMethodCatalog.TABLE_DIR}/wbx.data"
        byKeep(listOf(0.0, 0.01, 0.5, 0.99), { keep -> engines(mapOf(wbx to cut(wbx, keep))) }) { keep, e ->
            val wubi = alike(e, InputMethodCatalog.WUBI, "wqiy")
            assertTrue("$keep: $wubi", wubi.startsWith("threw"))
            // the latch is the app's, per input method: the engine goes on typing the others
            assertTrue(!alike(e, InputMethodCatalog.PINYIN, "nihao").startsWith("threw"))
            alike(e, InputMethodCatalog.WUBI, "a")
            assertEquals("$keep", e.kotlinErrors.map { it.javaClass }, e.rustErrors.map { it.javaClass })
        }
    }

    @Test
    fun englishCutShortAnswersAsKotlinsAndPinyinStillTypes() {
        val english = InputMethodCatalog.ENGLISH_DATA
        byKeep(listOf(0.0, 0.01, 0.5, 0.99), { keep -> engines(mapOf(english to cut(english, keep))) }) { keep, e ->
            alike(e, InputMethodCatalog.ENGLISH, "hello")
            assertTrue(!alike(e, InputMethodCatalog.PINYIN, "nihao").startsWith("threw"))
            assertEquals("$keep", e.kotlinErrors.map { it.javaClass }, e.rustErrors.map { it.javaClass })
        }
    }

    @Test
    fun aMergedDictionaryCutShortIsToldAndUnreadAsKotlinsIs() {
        val whole = File(dir, "merged.ymd")
        val lines = UatEngines.fixture("dict-words.txt").readLines().map { line ->
            val parts = line.split(" ")
            "${parts[0]} ${parts.drop(1).joinToString("'")} 0.0"
        }
        DictionaryCompiler.compile(listOf(lines.asSequence()), whole, names = listOf("dict-words"))
        val (word, pinyin) = lines.first().split(" ")
        val keys = pinyin.replace("'", "")
        val make = { keep: Double ->
            val file = File(dir, "merged-$keep.ymd").apply { writeBytes(whole.readBytes().let { it.copyOf((it.size * keep).toInt()) }) }
            engines(emptyMap(), file)
        }
        byKeep(listOf(0.0, 0.1, 0.5, 0.9, 1.0), make) { keep, e ->
            val typed = alike(e, InputMethodCatalog.PINYIN, keys)
            e.kotlin.reload()
            e.rust.reload()
            assertEquals("$keep", typed, alike(e, InputMethodCatalog.PINYIN, keys))
            assertEquals("$keep", e.kotlinErrors.map { it.javaClass }, e.rustErrors.map { it.javaClass })
            // else two empty lists would pass: a file cut short is told, a whole one's word offered
            if (keep > 0.0 && keep < 1.0) assertTrue("$keep: none told", e.kotlinErrors.isNotEmpty())
            if (keep == 1.0) assertTrue("whole: $typed", word in typed.split(", "))
        }
    }
}
