/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHomophones
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.EngineUnavailable
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.junit.AfterClass
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.BeforeClass
import org.junit.Test
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.lang.reflect.Modifier
import java.nio.file.Files

/**
 * Every door of [EngineDoors] where there is no engine: the Rust one without its data (a fresh install, the pack gone)
 * and [EngineUnavailable] (no library) answer alike. Those needing no data answer as nothing there, since the host calls
 * them where it catches nothing; those of the user's words and of typing throw, over a user directory that has words,
 * as an empty list would be a lie. A door missing from the table fails the test.
 */
class NoDataDoorsTest {

    private enum class Kind { ANSWERS, USER_DATA, NEEDS_DATA }

    // [expected] for those that answer; [againstKotlin]: needing no user data, so Kotlin's engine with none answers it too
    private class Door(val kind: Kind, val expected: Any? = null, val againstKotlin: Boolean = false, val call: EngineDoors.() -> Any?)

    private fun answers(expected: Any?, againstKotlin: Boolean = false, call: EngineDoors.() -> Any?) = Door(Kind.ANSWERS, expected, againstKotlin, call)

    private fun userData(call: EngineDoors.() -> Any?) = Door(Kind.USER_DATA, call = call)

    private fun needsData(call: EngineDoors.() -> Any?) = Door(Kind.NEEDS_DATA, call = call)

    private val ink = Action.Ink(0)
    private val glide = Glide(floatArrayOf(0f, 0f), GlideLayout(listOf('n' to (0f to 0f))))
    private val ask = VoiceEdits.Ask("你好", "ni hao", "泥好", null, hint = false)
    private val homophones = homophonesOf(RsHomophones(emptyList(), emptyList(), 0u), emptyMap())
    private val word = UserWord("你好", "ni hao", UserWord.Kind.ADDED)

    // by name and arity, as the JVM sees the interface: settings and useHabits as their getter and setter
    private val table: Map<String, Door> = mapOf(
        "getSettings/0" to answers(SETTINGS, againstKotlin = true) { settings = SETTINGS; settings },
        "setSettings/1" to answers(Unit) { settings = SETTINGS },
        "getUseHabits/0" to answers(false, againstKotlin = true) { useHabits = false; useHabits },
        "setUseHabits/1" to answers(Unit) { useHabits = true },
        "learning/4" to answers(
            listOf(BackupResult(), LearningResult.Done(), false, LearningResult.Unavailable, LearningResult.Unavailable, LearningResult.Unavailable),
        ) {
            listOf(
                learning(null, BackupOp.SetAuto(true)),
                // held: what useHabits answers after
                learning(null, LearningOp.UseHabits(false)),
                useHabits,
                learning(null, LearningOp.ClearLearned(all = false)),
                learning(null, LearningOp.Overview),
                learning(PINYIN, LearningOp.ListItems(LearningOp.Listed.PINS)),
            )
        },
        "context/8" to answers(false) { context(PINYIN, "你好") },
        "getInkEnded/0" to answers(HandwritingSession.NO_PIECE, againstKotlin = true) { inkEnded },
        "tableKeyboard/1" to answers(null, againstKotlin = true) { tableKeyboard(PINYIN) },
        "tableKeys/1" to answers(emptySet<Char>(), againstKotlin = true) { tableKeys(PINYIN) },
        // Kotlin's reads 生僻字's set from the data, and throws without it
        "withheld/1" to answers(false) { withheld("臺") },
        "withheldOf/1" to answers(listOf(false, false)) { withheldOf(listOf("臺", "你")).toList() },
        "voiceSaid/3" to answers(Unit) { voiceSaid("你好", null, hinted = false) },
        "voiceEditsEnd/0" to answers(Unit) { voiceEditsEnd() },
        "voiceStretches/1" to answers(Unit) { voiceStretches(listOf("你好")) },
        "reload/0" to answers(Unit) { reload() },
        "voicePutIn/1" to answers(false to null) { voicePutIn("你好").let { it.open to it.ask } },
        "voiceConfirm/2" to answers(null) { voiceConfirm("泥好", "你好") },
        "close/0" to answers(Unit) { close() },
        "awaitWrites/1" to answers(true) { close(); awaitWrites(5_000) },
        "userWords/0" to userData { userWords() },
        "userWords/1" to userData { userWords(UserWord.Kind.ADDED) },
        "userWordCounts/0" to userData { userWordCounts() },
        "addWord/2" to userData { addWord("测试", "ce shi") },
        "blockWord/2" to userData { blockWord("你好", "ni hao") },
        "removeWords/1" to userData { removeWords(listOf(word)) },
        "englishWords/0" to userData { englishWords() },
        "addEnglishWord/1" to userData { addEnglishWord("youmo") },
        "forgetEnglishWords/1" to userData { forgetEnglishWords(listOf("youmo")) },
        "restoreEnglishCorrection/1" to userData { restoreEnglishCorrection(listOf("youmo")) },
        "importWords/2" to userData { importWords(sequenceOf("测试 ce shi"), "a.txt") },
        "importBatches/0" to userData { importBatches() },
        "dropImport/1" to userData { dropImport(1) },
        "restoreImport/1" to userData { restoreImport(1) },
        "importedWords/1" to userData { importedWords(null) },
        "exportWords/0" to userData { exportWords() },
        "voiceRemember/1" to userData { voiceRemember(ask) },
        "voiceForget/1" to userData { voiceForget(ask) },
        "rareHeld/2" to userData { rareHeld(listOf("臺")) },
        "onEvent/5" to needsData { onEvent(PINYIN, EngineEvent.CHAR, 'n'.code) },
        "candidates/3" to needsData { candidates(PINYIN, 0, 5) },
        "offers/2" to needsData { offers(PINYIN, 0) },
        "make/1" to needsData { make(PINYIN) },
        "ink/3" to needsData { ink(ink, true, PINYIN) },
        "inkSent/2" to needsData { inkSent(ink, PINYIN) },
        "glide/2" to needsData { glide(PINYIN, glide) },
        "sameCodes/2" to needsData { sameCodes(listOf("你好"), listOf(PINYIN)) },
        "pinyinOf/1" to needsData { pinyinOf("你好") },
        "pinyinsOf/1" to needsData { pinyinsOf(listOf("你好")) },
        "charSyllables/0" to needsData { charSyllables() },
        "card/5" to needsData { card(PINYIN, 0, "你好") },
        "charCardOf/2" to needsData { charCardOf("你", null) },
        "wordBoundaries/1" to needsData { wordBoundaries(listOf("你好")) },
        "logProbs/1" to needsData { logProbs(listOf("你好")) },
        "voiceHomophones/1" to needsData { voiceHomophones(listOf(word)) },
        "voicePick/4" to needsData { voicePick(homophones, "泥好", "", emptyList()) },
        "voiceAlike/1" to needsData { voiceAlike("你好") },
        "rareGrid/0" to needsData { rareGrid() },
    )

    @Test
    fun theTableNamesEveryDoor() {
        val doors = EngineDoors::class.java.methods
            .filter { !it.isSynthetic && !Modifier.isStatic(it.modifiers) && it.name != "getBroken" }
            .map { "${it.name}/${it.parameterCount}" }
            .toSet()
        assertEquals("doors the table leaves out", emptySet<String>(), doors - table.keys)
        assertEquals("rows of no door", emptySet<String>(), table.keys - doors)
    }

    private fun noEngines(): List<Pair<String, () -> EngineDoors>> = listOf(
        "Rust's, its data missing" to { rust { Opened.Missing("no $it") } },
        "Rust's, the text pack unusable" to { rust { Opened.Unavailable("text", "Missing") } },
        "no library" to { EngineUnavailable(UnsatisfiedLinkError("no libyoumo_engine_ffi.so")) },
    )

    private fun files(): Map<String, List<Byte>> =
        userDir.walkTopDown().filter { it.isFile }.associate { it.relativeTo(userDir).path to it.readBytes().toList() }

    @Test
    fun withNoEngineEachDoorAnswersOrThrowsAsTheTableSays() {
        val before = files()
        for ((engine, make) in noEngines()) {
            for ((name, door) in table) {
                val doors = make()
                val answered = runCatching { door.call(doors) }
                when (door.kind) {
                    Kind.ANSWERS -> assertEquals("$engine: $name", door.expected, answered.getOrElse { fail("$engine: $name threw $it"); null })
                    Kind.USER_DATA, Kind.NEEDS_DATA -> {
                        val thrown = answered.exceptionOrNull()
                        assertTrue("$engine: $name answered ${answered.getOrNull()}, thrown $thrown", thrown is IOException)
                    }
                }
                runCatching { doors.close() }
            }
        }
        // since no-fallback these run before a text pack is imported: the user's words left as they were
        assertEquals(before, files())
    }

    // those that touch no user data answer as Kotlin's engine with no data answers them
    @Test
    fun theDataFreeDoorsAnswerAsKotlinsEngineWithNoData() {
        for ((name, door) in table.filterValues { it.againstKotlin }) {
            val kotlin = Engines({ throw FileNotFoundException(it) }, null, offHostThread = null)
            assertEquals(name, door.expected, runCatching { door.call(kotlin) }.getOrElse { throw AssertionError("$name threw", it) })
            kotlin.close()
        }
    }

    private fun rust(open: (String) -> Opened): EngineDoors = RustEngines(
        RustEngines.Parts(
            open = open, userDir = userDir, clock = CLOCK, background = false,
            packUnavailable = { kind, status -> FileNotFoundException("the $kind pack is $status") },
        ),
    )

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    companion object {
        private const val PINYIN = InputMethodCatalog.PINYIN
        private val SETTINGS = EngineSettings(modelLevel = ModelLevel.LOW, pageSize = 7)
        private val CLOCK = object : Clock {
            override fun now() = 1_765_000_000_000L
            override fun offset(at: Long) = 8 * 3_600_000
            override fun uptimeMillis() = 1000L
        }
        private val libc: LibC by lazy { Native.load("c", LibC::class.java) }
        private lateinit var userDir: File

        // what a user has: added and English words, and an import, written by the engine with its data
        @BeforeClass
        @JvmStatic
        fun words() {
            userDir = Files.createTempDirectory("no-data-doors").toFile()
            val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
            val open = { path: String ->
                val file = if (path == InputMethodCatalog.PINYIN_DATA) File(parity, "fixture.data") else File(parity, "engine/files/$path")
                val fd = if (file.isFile) libc.open(file.path, 0) else -1
                if (fd < 0) Opened.Missing("no $path") else Opened.Region(fd, 0u, file.length().toULong())
            }
            val engine = RustEngines(RustEngines.Parts(open = open, userDir = userDir, clock = CLOCK, background = false))
            engine.settings = SETTINGS
            engine.addWord("你好", "ni hao")
            engine.addEnglishWord("youmo")
            engine.importWords(sequenceOf("你们 ni men"), "a.txt")
            assertTrue(engine.userWordCounts().values.sum() > 0)
            engine.close()
            assertTrue(engine.awaitWrites(5_000))
        }

        @AfterClass
        @JvmStatic
        fun cleanUp() {
            userDir.deleteRecursively()
        }
    }
}
