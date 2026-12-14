/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.rs.ffi.AddressData
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineListener
import org.fcitx.fcitx5.android.engine.rs.ffi.ErrorKind
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterTypeUtf16
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.ffi.RsNineKeys
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSettings
import org.fcitx.fcitx5.android.engine.rs.ffi.RsStart
import org.fcitx.fcitx5.android.engine.rs.ffi.RustEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.Time
import org.fcitx.fcitx5.android.engine.rs.ffi.libraryReady
import org.fcitx.fcitx5.android.engine.rs.ffi.use
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.FileNotFoundException
import java.nio.ByteBuffer
import java.nio.file.Files
import java.util.concurrent.Executor
import kotlin.concurrent.thread

/** The Rust engine through its generated bindings, typing and learning as the Kotlin engine does on the same files. */
class RustEngineSmokeTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val files = File(parity, "engine/files")

    private fun fileOf(path: String) = if (path == InputMethodCatalog.PINYIN_DATA) File(parity, "fixture.data") else File(files, path)

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    /** Opens each file as the app's listener would, a descriptor the engine then owns. */
    private inner class Listener : EngineListener {
        val opened = mutableListOf<String>()
        val errors = mutableListOf<String>()

        override fun open(path: String): Opened {
            opened += path
            val file = fileOf(path)
            if (!file.isFile) return Opened.Missing("no $path")
            val fd = libc.open(file.path, 0)
            if (fd < 0) return Opened.Missing("$path did not open")
            return Opened.Region(fd, 0u, file.length().toULong())
        }

        override fun onError(kind: ErrorKind, message: String) {
            errors += "$kind $message"
        }

        override fun unkept() = Unit
        override fun shows(text: String, emoji: Boolean) = true
        override fun now() = NOW
        override fun offset(at: Long) = ZONE
        override fun savePhrases(text: String) = true
        override fun saveCommonWords(text: String) = true
        override fun dictionaryPending() = false
        override fun mergedUnreadable() = Unit
        override fun addresses(): AddressData? = null
        override fun putAddresses(data: AddressData, merge: Boolean) = Unit
        override fun log(level: Int, message: String) = Unit
    }

    private fun time() = Time(NOW, 1000, ZONE)

    private fun rust(userDir: File?, listener: Listener): RustEngine {
        val start = RsStart(
            userDir = userDir?.path, installFile = null, appVersion = "0.7.1", legacyFiles = emptyList(), additions = null,
            background = false, readsAhead = false, simplifier = false, kernel = null, time = time(),
        )
        return RustEngine.open(listener, start).also { it.setSettings(settingsOf(SETTINGS)) }
    }

    private fun kotlin(): Engines {
        val inPlace = Executor { it.run() }
        val clock = object : Clock {
            override fun now() = NOW
            override fun offset(at: Long) = ZONE
            override fun uptimeMillis() = 1000L
        }
        val blobs = Blobs { path ->
            fileOf(path).takeIf { it.isFile }?.let { ByteBuffer.wrap(it.readBytes()) } ?: throw FileNotFoundException(path)
        }
        return Engines(blobs, null, warmUps = inPlace, contextReads = inPlace, clock = clock, background = inPlace, offHostThread = null)
            .also { it.settings = SETTINGS }
    }

    private fun RustEngine.typed(keys: String): List<String> {
        for (c in keys) onEvent(time(), PINYIN, EngineEvent.CHAR, c.code, true, null)
        return candidates(PINYIN, 0, 10).map { it.text }
    }

    private fun Engines.typed(keys: String): List<String> {
        make(PINYIN)
        for (c in keys) onEvent(PINYIN, EngineEvent.CHAR, c.code, true, null)
        return candidates(PINYIN, 0, 10).map { it.text }
    }

    @Test
    fun typesAndLearnsAsTheKotlinEngineDoesAndKeepsItOnDisk() {
        val dir = Files.createTempDirectory("rust-engine").toFile()
        try {
            val listener = Listener()
            val rust = rust(dir, listener)
            val kotlin = kotlin()
            val before = rust.typed("nihao")
            assertEquals(kotlin.typed("nihao"), before)
            assertTrue("the fixture offers words", before.size > AT)

            val picked = rust.onEvent(time(), PINYIN, EngineEvent.PICK, AT, true, null)
            assertEquals(before[AT], picked.commit)
            assertEquals(picked.commit, kotlin.onEvent(PINYIN, EngineEvent.PICK, AT, true, null).commit)
            val after = rust.typed("nihao")
            assertNotEquals("the pick moved it", before, after)
            assertEquals(kotlin.typed("nihao"), after)

            rust.onEvent(time(), PINYIN, EngineEvent.RESET, EngineEvent.RESET_DROP, true, null)
            rust.closeEngine()
            assertTrue(rust.awaitWrites(5000uL))
            rust.close()
            kotlin.close()
            assertTrue("the data mapped: ${listener.opened}", InputMethodCatalog.PINYIN_DATA in listener.opened)
            assertEquals(emptyList<String>(), listener.errors)

            rust(dir, Listener()).use { again -> assertEquals("read back from the disk", after, again.typed("nihao")) }
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun aPreloadOnAnotherThreadLeavesAnEngineToBeMadeAsBefore() {
        val preloaded = thread { preloadRustEngine() }
        preloaded.join()
        assertTrue(libraryReady())
        val rust = rust(null, Listener())
        try {
            assertEquals(0u, rust.panics())
        } finally {
            rust.closeEngine()
        }
    }

    @Test
    fun aDoorAfterCloseAnswersClosed() {
        val rust = rust(null, Listener())
        rust.closeEngine()
        val thrown = runCatching { rust.candidates(PINYIN, 0, 1) }.exceptionOrNull()
        assertTrue("$thrown", thrown is EngineException.Closed)
        rust.close()
    }

    @Test
    fun anotherThreadIsRefused() {
        rust(null, Listener()).use { rust ->
            var thrown: Throwable? = null
            Thread { thrown = runCatching { rust.candidates(PINYIN, 0, 1) }.exceptionOrNull() }.apply { start(); join() }
            assertTrue("$thrown", thrown is EngineException.OffThread)
            assertTrue("its own thread still types", rust.typed("ni").isNotEmpty())
        }
    }

    @Test
    fun aLoneSurrogateCrosses() {
        rust(null, Listener()).use { rust ->
            val lone = "a\uD800b\uDC00"
            assertEquals(lone, FfiConverterTypeUtf16.lift(FfiConverterTypeUtf16.lower(lone)))
            assertEquals(1, rust.logProbs(listOf(lone)).size)
        }
    }

    private companion object {
        const val NOW = 1_765_000_000_000L
        const val ZONE = 8 * 3_600_000
        const val AT = 3
        const val PINYIN = InputMethodCatalog.PINYIN
        val SETTINGS = EngineSettings(modelLevel = ModelLevel.LOW)
        val libc: LibC = Native.load("c", LibC::class.java)

        fun settingsOf(s: EngineSettings) = RsSettings(
            shuangpin = s.shuangpin, shuangpinKeysShown = s.shuangpinKeysShown, shuangpinUnpairedSlips = s.shuangpinUnpairedSlips,
            fuzzy = s.fuzzy.map { it.name }, typos = s.typos, prediction = s.prediction, spacePicksPrediction = s.spacePicksPrediction,
            emoji = s.emoji, chaizi = s.chaizi, builtInPhrases = s.builtInPhrases, pageSize = s.pageSize, modelLevel = s.modelLevel.name,
            latinWords = s.latinWords, abbreviations = s.abbreviations, tables = emptyMap(), nineKeys = RsNineKeys.Named("standard"),
            ownKeys = s.ownKeys, englishSuggest = s.englishSuggest, englishAutoSpace = s.englishAutoSpace,
            candidateReading = s.candidateReading.name,
            strokeSingles = s.strokeSingles, strokeMode = s.strokeMode, auxCode = s.auxCode, wubi98 = s.wubi98,
        )
    }
}
