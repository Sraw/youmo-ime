/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.device.CorePin
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.learn.KeptAside
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.rs.ffi.CandidateAct
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineListener
import org.fcitx.fcitx5.android.engine.rs.ffi.ErrorKind
import org.fcitx.fcitx5.android.engine.rs.ffi.NoHandle
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAdditions
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCharSyllables
import org.fcitx.fcitx5.android.engine.rs.ffi.RsImported
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLearningOp
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLearningResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSettings
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSnapshot
import org.fcitx.fcitx5.android.engine.rs.ffi.RsStart
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTableKeyboard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsUserWordKind
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceSet
import org.fcitx.fcitx5.android.engine.rs.ffi.RustEngineInterface
import org.fcitx.fcitx5.android.engine.rs.ffi.TextShown
import org.fcitx.fcitx5.android.engine.rs.ffi.Time
import org.fcitx.fcitx5.android.engine.rs.ffi.Utf16
import org.fcitx.fcitx5.android.engine.runtime.EngineAdditions
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineRemaking
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.TableBoard
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.store.Unsaved
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.lang.reflect.Proxy
import java.nio.file.Files
import java.util.Collections
import java.util.concurrent.Executor
import java.util.concurrent.RejectedExecutionException

/** [RustEngines]: what the binding throws as the app's exceptions, and the doors over a fake binding and the real one (conversions: [RustEngineConversionsTest]). */
class RustEnginesTest {
    @get:Rule
    val t = Told()

    // ---- the doors over a fake binding

    private class Fake(val answers: MutableMap<String, (Array<Any?>) -> Any?> = HashMap()) {
        // the host's thread's and a test's
        val calls: MutableList<String> = Collections.synchronizedList(ArrayList())
        var closed = 0
        lateinit var listener: EngineListener

        val open: (EngineListener, RsStart) -> RustEngineInterface = { l, _ ->
            listener = l
            Proxy.newProxyInstance(javaClass.classLoader, arrayOf(RustEngineInterface::class.java, AutoCloseable::class.java)) { _, m, args ->
                val name = m.name.substringBefore('-')
                calls += name
                if (name == "close") closed++
                answers[name]?.invoke(args ?: emptyArray()) ?: DEFAULTS[name]
            } as RustEngineInterface
        }
    }

    private fun parts(
        onError: (IOException) -> Unit = {},
        additions: () -> RustEngines.Added? = { null },
        between: Executor? = null,
        panicked: (Int) -> Unit = {},
    ) = RustEngines.Parts(open = { Opened.Missing(it) }, onError = onError, additions = additions, clock = CLOCK, between = between, panicked = panicked)

    @Test
    fun aTableKeyboardAnsweredAgainIsTheOneHeld() {
        val wubi = InputMethodCatalog.WUBI
        var answer = RsTableKeyboard(wubi, listOf(';'.code.toUShort(), 'a'.code.toUShort()), true, "ROOTS", true, false)
        val engines = RustEngines(parts(), Fake(mutableMapOf("tableKeyboard" to { _ -> answer })).open)
        val first = engines.tableKeyboard(wubi)!!
        assertSame(first, engines.tableKeyboard(wubi))
        answer = answer.copy(keys = answer.keys.reversed())
        assertSame("another answer, the same keyboard: the one held", first, engines.tableKeyboard(wubi))
        engines.settings = engines.settings.copy(wubi98 = true)
        val of98 = engines.tableKeyboard(wubi)!!
        assertSame("98's roots", RustTables.roots(wubi, wubi98 = true), of98.roots)
        assertFalse(of98 === first)
        for (board in TableBoard.entries) assertSame("$board", of98.roots, engines.tableKeyboard(wubi + board.session)!!.roots)
        answer = answer.copy(lookingUp = false)
        assertFalse(engines.tableKeyboard(wubi)!!.lookingUp)
    }

    // half a character a text field was left with: the binding's strings cannot hold it, and throw
    @Test
    fun aWordWithHalfACharacterIsAddedAsAFileWouldHaveIt() {
        val given = ArrayList<Any?>()
        val fake = Fake(mutableMapOf("addWord" to { a -> given.addAll(a.drop(1)) }, "blockWord" to { a -> given.addAll(a.drop(1)) }))
        val engines = RustEngines(parts(), fake.open)
        assertTrue(engines.addWord("你\uD83D", "ni'hao"))
        assertTrue(engines.blockWord("你好", "ni'hao\uDE00"))
        assertEquals(listOf("你?", "ni'hao", "你好", "ni'hao?"), given)
    }

    @Test
    fun awaitWritesTellsATimeoutAndLetsTheHandleGoOnlyOnceDone() {
        var writing = true
        val asked = ArrayList<Long>()
        val fake = Fake(mutableMapOf("awaitWrites" to { a -> asked += a[0] as Long; !writing }))
        val engines = RustEngines(parts(), fake.open)
        engines.close()
        assertFalse(engines.awaitWrites(5))
        assertEquals("still writing: the handle kept", 0, fake.closed)
        writing = false
        assertTrue(engines.awaitWrites(-1))
        assertEquals(listOf(5L, 0L), asked)
        assertEquals(1, fake.closed)
        assertTrue(fake.calls.indexOf("closeEngine") < fake.calls.indexOf("awaitWrites"))
    }

    // the provider may read them after the engine is closed: a handle let go would throw
    @Test
    fun theCountsAreReadAfterTheHandleIsLetGo() {
        val fake = Fake(mutableMapOf("awaitWrites" to { _ -> true }, "panics" to { _ -> 2 }, "busy" to { _ -> 1L }, "kernel" to { _ -> "SDOT" }))
        val engines = RustEngines(parts(), fake.open)
        assertEquals(1L, engines.busy)
        engines.close()
        assertTrue(engines.awaitWrites(5))
        fake.calls.clear()
        assertEquals(0L, engines.busy)
        assertEquals(2, engines.panics)
        assertEquals("SDOT", engines.kernel)
        assertTrue("waited for once: the handle is not asked again", engines.awaitWrites(5))
        assertEquals(emptyList<String>(), fake.calls)
        assertEquals(1, fake.closed)
    }

    // a factory throwing past the engine's open leaves no one to close it: its writes would go on beside the next engine's
    @Test
    fun anEngineThatFailsAfterItsOpenIsClosed() {
        // a proxy cannot throw the binding's checked EngineException: a panic as the door turns it ([thrown])
        val fake = Fake(mutableMapOf("setSettings" to { _ -> throw IllegalStateException("the Rust engine panicked") }, "awaitWrites" to { _ -> true }))
        assertThrows(IllegalStateException::class.java) { RustEngines(parts(), fake.open) }
        assertTrue(fake.calls.indexOf("closeEngine") in 0 until fake.calls.indexOf("awaitWrites"))
        assertEquals(1, fake.closed)
    }

    @Test
    fun whatTheBindingThrowsComesOutAsTheAppsExceptions() {
        val panicked = ArrayList<Int>()
        val parts = RustEngines.Parts(
            open = { Opened.Missing(it) }, clock = CLOCK, panicked = { panicked += it },
            packUnavailable = { kind, status -> FileNotFoundException("$kind $status") },
        )
        fun thrown(e: EngineException) = RustEngines.thrown(e, parts) { 2 }
        assertTrue(thrown(EngineException.Data("engine/pinyin.data", "bad")) is DataFormatException)
        assertEquals(IOException::class.java, thrown(EngineException.Io("engine/pinyin.data", "gone")).javaClass)
        assertEquals("text Missing", (thrown(EngineException.PackUnavailable("text", "Missing")) as FileNotFoundException).message)
        assertTrue(thrown(EngineException.Panic("boom")) is IllegalStateException)
        assertEquals(listOf(2), panicked)
        for (e in listOf(EngineException.OffThread(), EngineException.Reentry(), EngineException.Closed())) {
            assertSame(e, (thrown(e) as IllegalStateException).cause)
        }
    }

    // an engine that panicked opening fails every door till the host restarts: the doors needing no data answer, the
    // rest throw what the host drops the key on without latching, and the panic is told once
    @Test
    fun anEngineBrokenOpeningAnswersTheDataFreeDoorsAndThrowsRemakingAtTheRest() {
        val panicked = ArrayList<Int>()
        val fake = Fake(mutableMapOf("broken" to { _ -> true }, "panics" to { _ -> 1 }))
        val panic = EngineException.Panic("the engine panicked opening")
        val delegate = fake.open
        val broken = RustEngines(parts(panicked = { panicked += it })) { l, s ->
            object : RustEngineInterface by delegate(l, s) {
                override fun voiceEditsEnd() = throw panic
                override fun context(time: Time, im: String, before: Utf16, learning: Boolean, cleared: Boolean, started: Boolean, after: Utf16?, selected: Boolean, said: Boolean) = throw panic
                override fun userWords(kind: RsUserWordKind?) = throw panic
                override fun candidates(im: String, from: Int, count: Int) = throw panic
                override fun learning(time: Time, im: String?, op: RsLearningOp, shown: TextShown?, act: CandidateAct?) = throw panic
                override fun inkEnded() = throw panic
                override fun useHabits() = throw panic
                override fun tableKeys(im: String) = throw panic
            }
        }
        assertFalse("seen at the first door that answers so", broken.broken)
        broken.voiceEditsEnd()
        assertTrue(broken.broken)
        assertFalse(broken.context(PINYIN, "你好"))
        assertThrows(EngineRemaking::class.java) { broken.userWords() }
        assertThrows(EngineRemaking::class.java) { broken.candidates(PINYIN, 0, 1) }
        // the learning door's own no-engine answers: a setting held, the rest not now
        assertEquals(LearningResult.Done(), broken.learning(null, LearningOp.UseHabits(false)))
        assertFalse(broken.useHabits)
        assertEquals(LearningResult.Unavailable, broken.learning(null, LearningOp.Overview))
        assertEquals(Action.Ink.NO_PIECE, broken.inkEnded)
        assertEquals(emptySet<Char>(), broken.tableKeys(PINYIN))
        assertEquals("told once, not at each door", listOf(1), panicked)
    }

    // a door's panic on a sound engine is that key's alone: not the restart's
    @Test
    fun aDoorsPanicOnASoundEngineIsNotRemaking() {
        val delegate = Fake().open
        val engines = RustEngines(parts()) { l, s ->
            object : RustEngineInterface by delegate(l, s) {
                override fun candidates(im: String, from: Int, count: Int) = throw EngineException.Panic("a door")
            }
        }
        assertFalse(engines.broken)
        assertThrows("not an IOException: no latch, no restart", IllegalStateException::class.java) { engines.candidates(PINYIN, 0, 1) }
    }

    @Test
    fun aCallbackThatThrowsIsThrownAfterTheCallNotIntoTheBinding() {
        val fake = Fake(
            mutableMapOf(
                "learning" to { a ->
                    (a[3] as TextShown).shown("體")
                    assertFalse("the binding hears no", (a[4] as CandidateAct).act(1, 2, "x"))
                    RsLearningResult.Done(0)
                },
            ),
        )
        val engines = RustEngines(parts(), fake.open)
        val thrown = runCatching {
            engines.learning("pinyin", LearningOp.Pin(2, "x"), shown = { throw IllegalArgumentException("shown") }, act = { _, _, _ -> error("act") })
        }.exceptionOrNull()
        assertEquals("the first", "shown", thrown?.message)
        // act null: no callback, the engine presses
        fake.answers["learning"] = { a -> assertNull(a[4]); RsLearningResult.Done(3) }
        assertEquals(LearningResult.Done(3), engines.learning(null, LearningOp.Overview))
    }

    @Test
    fun settingsKeepTheCallersObjectAndTellTheOwnKeys() {
        val sent = ArrayList<RsSettings>()
        val fake = Fake(mutableMapOf("setSettings" to { a -> sent += a[0] as RsSettings; Unit }))
        val engines = RustEngines(parts(), fake.open)
        assertEquals("the default told at the start", listOf(rsSettings(EngineSettings())), sent)
        val first = EngineSettings(pageSize = 5)
        engines.settings = first
        engines.settings = first.copy()
        assertSame("an equal one leaves the first held, as Engines does", first, engines.settings)
        assertEquals(2, sent.size)
        val own = listOf("qwe", "rty", "uio", "pas", "dfg", "hjk", "lzx", "cvb", "nm")
        engines.settings = first.copy(ownKeys = own)
        val code = NineKeyLetters.custom(own).codes[0]
        assertEquals(NineKeyLetters.custom(own), NineKeyLetters.ofCode(code.code))
        engines.settings = first
        assertNull("none told after one was", NineKeyLetters.ofCode(code.code))
    }

    @Test
    fun theListenerSavesThroughTheAdditionsAndTellsErrorsByKind() {
        val saved = ArrayList<String>()
        var refuse = false
        val errors = ArrayList<IOException>()
        val additions = EngineAdditions(
            phrases = "", dictionaries = "", dictionary = { null },
            savePhrases = { p -> if (refuse) throw IOException("not read") else saved += CustomPhrases.format(p.all) },
            saveCommonWords = { w -> saved += w.format() },
            dictionaryPending = { true },
        )
        val fake = Fake()
        val engines = RustEngines(parts(onError = { errors += it }, additions = { RustEngines.Added(additions, null, null) }), fake.open)
        val l = fake.listener
        assertTrue(l.savePhrases("ni,1=你\n"))
        assertEquals(listOf("ni,1=你\n"), saved)
        refuse = true
        assertFalse(l.savePhrases("ni,1=你\n"))
        assertTrue(l.saveCommonWords(CommonWords.parse("").words.format()))
        assertTrue(l.dictionaryPending())
        l.onError(ErrorKind.KEPT_ASIDE, "a")
        l.onError(ErrorKind.UNSAVED, "b")
        l.onError(ErrorKind.DATA, "c")
        l.onError(ErrorKind.RESTORE_UNREADABLE, "d")
        assertTrue(errors[0] is KeptAside)
        assertTrue(errors[1] is Unsaved)
        assertEquals(IOException::class.java, errors[2].javaClass)
        assertTrue(errors[3] is RestoreStash.Unreadable)
        assertEquals(CLOCK.offset(1), l.offset(1))
        RustEngines(RustEngines.Parts(open = { throw SecurityException("x") }, clock = CLOCK), fake.open)
        assertTrue("an open that throws is a missing file", fake.listener.open("p") is Opened.Missing)
        engines.close()
    }

    @Test
    fun theMergedDictionaryCrossesByPathAndStampAndAnUnreadOneIsTold() {
        var starts = ArrayList<RsStart>()
        val fake = Fake()
        val open: (EngineListener, RsStart) -> RustEngineInterface = { l, s -> starts += s; fake.open(l, s) }
        val errors = ArrayList<IOException>()
        RustEngines(parts(onError = { errors += it }, additions = { throw IOException("unread") }), open)
        assertTrue(starts.single().additions!!.unread)
        assertEquals(1, errors.size)
        starts = ArrayList()
        val noFile = EngineAdditions(phrases = "p", dictionaries = "d", dictionary = { null }, commonWords = "c", rareChars = "r", dictionaryStale = true)
        RustEngines(parts(additions = { RustEngines.Added(noFile, File("/m"), File("/i")) }), open)
        assertEquals(RsAdditions("p", "d", "c", "r", null, "/i", true, false), starts.single().additions)
    }

    // a merged file that threw leaves the user's words unknown, at a reload too
    @Test
    fun aMergedDictionaryThatThrowsIsUnknownTillItsDictionariesChange() {
        val starts = ArrayList<RsStart>()
        val reloads = ArrayList<RsAdditions>()
        val fake = Fake(mutableMapOf("reload" to { a -> reloads += a[1] as RsAdditions; Unit }))
        val open: (EngineListener, RsStart) -> RustEngineInterface = { l, s -> starts += s; fake.open(l, s) }
        val errors = ArrayList<IOException>()
        var names = "d"
        val additions = { EngineAdditions(phrases = "", dictionaries = names, dictionary = { throw IOException("cut short") }) }
        val engines = RustEngines(parts(onError = { errors += it }, additions = { RustEngines.Added(additions(), File("/m"), null) }), open)
        assertTrue(starts.single().additions!!.unread)
        engines.reload()
        assertTrue("the same dictionaries: still unknown", reloads.single().unread)
        assertEquals("told once", 1, errors.size)
        names = "e"
        engines.reload()
        assertTrue(reloads.last().unread)
        assertEquals(2, errors.size)
    }

    // a stopped host's executor throws: the provider's get answers without the files, not with the throw
    @Test
    fun mappedFromAStoppedHostIsNone() {
        val fake = Fake(mutableMapOf("mapped" to { _ -> listOf("pinyin") }))
        val stopped = RustEngines(parts(between = { throw RejectedExecutionException("stopped") }), fake.open)
        assertNull(stopped.mappedFrom(100))
        val gone = RustEngines(parts(between = { throw IllegalStateException("gone") }), fake.open)
        assertNull(gone.mappedFrom(100))
        val inPlace = RustEngines(parts(between = { it.run() }), fake.open)
        assertEquals(listOf("pinyin"), inPlace.mappedFrom(100))
    }

    // the JNI door made after the engine's open: one that fails closes the engine, as a factory throwing does
    @Test
    fun anEngineWhoseJniDoorFailsIsClosed() {
        val fake = Fake(mutableMapOf("awaitWrites" to { _ -> true }))
        // the fake is no RustEngine: the door's cast throws past the open
        assertThrows(ClassCastException::class.java) { RustEngines(parts().withJni(), fake.open) }
        assertTrue(fake.calls.indexOf("closeEngine") in 0 until fake.calls.indexOf("awaitWrites"))
        assertEquals(1, fake.closed)
    }

    private fun RustEngines.Parts.withJni() = RustEngines.Parts(open = open, onError = onError, additions = additions, clock = clock, between = between, panicked = panicked, jni = true)

    @Test
    fun rareHeldKeptByTheTextsIdentityTillAReload() {
        var asked = 0
        val fake = Fake(mutableMapOf("rareHeld" to { a -> asked++; (a[0] as List<*>).take(1) }))
        val engines = RustEngines(parts(), fake.open)
        val texts = listOf("鿏", "一")
        assertEquals(setOf("鿏"), engines.rareHeld(texts, keep = true))
        assertEquals(setOf("鿏"), engines.rareHeld(texts, keep = true))
        assertEquals(1, asked)
        engines.rareHeld(texts.toList(), keep = true)
        assertEquals("other texts", 2, asked)
        engines.reload()
        engines.rareHeld(texts, keep = true)
        assertEquals(3, asked)
    }

    // the clipboard's search keeps its matcher by the map's identity (ClipboardWindow.matcherOf)
    @Test
    fun theCharReadingsCrossOnceAnEngineOneMapEachAsk() {
        var asked = 0
        val fake = Fake(mutableMapOf("charSyllables" to { _ -> asked++; listOf(RsCharSyllables('你'.code.toUInt(), listOf(1))) }))
        val engines = RustEngines(parts(), fake.open)
        val first = engines.charSyllables()
        assertSame(first, engines.charSyllables())
        assertEquals(listOf(1), first['你'.code]?.toList())
        assertEquals(1, asked)
    }

    @Test
    fun aTalksHomophonesCrossOnceForAllItsPicksTillOthersCome() {
        var sets = 0
        val picked = ArrayList<RsVoiceSet>()
        val fake = Fake(mutableMapOf("voiceSet" to { _ -> sets++; RsVoiceSet(NoHandle) }, "voicePickIn" to { a -> picked += a[0] as RsVoiceSet; a[1] }))
        val engines = RustEngines(parts(), fake.open)
        val one = VoiceHomophones(listOf(VoiceHomophones.Word("你好", listOf(intArrayOf(1, 2)), 0f)), emptySet(), 0)
        val other = VoiceHomophones(emptyList(), setOf("你好"), 0)
        assertEquals("你", engines.voicePick(one, "你", "", emptyList()))
        engines.voicePick(one, "好", "", emptyList())
        assertEquals("one set for a talk", 1, sets)
        assertTrue(picked[0] === picked[1])
        engines.voicePick(other, "好", "", emptyList())
        assertEquals("another talk's homophones: a set of their own", 2, sets)
        assertFalse(picked[1] === picked[2])
        engines.voicePick(one, "好", "", emptyList())
        assertEquals("only the last kept", 3, sets)
        assertFalse("no pick by the whole table", "voicePick" in fake.calls)
    }

    @Test
    fun theKernelAndItsTrialCrossAsTheProfileHasThem() {
        val starts = ArrayList<RsStart>()
        val fake = Fake()
        val open: (EngineListener, RsStart) -> RustEngineInterface = { l, s -> starts += s; fake.open(l, s) }
        RustEngines(RustEngines.Parts(open = { Opened.Missing(it) }, clock = CLOCK, kernel = "SDOT", kernelTested = true), open)
        RustEngines(RustEngines.Parts(open = { Opened.Missing(it) }, clock = CLOCK), open)
        assertEquals(listOf("SDOT" to true, null to false), starts.map { it.kernel to it.kernelTested })
    }

    @Test
    fun rareHeldSendsNoTextsWhileTheGateHoldsNoneTillAReloadOrSettings() {
        var asked = 0
        var none = true
        val fake = Fake(mutableMapOf("rareHeld" to { a -> asked++; (a[0] as List<*>).take(1) }, "rareHoldsNone" to { _ -> none }))
        val engines = RustEngines(parts(), fake.open)
        val texts = listOf("鿏", "一")
        assertEquals(emptySet<String>(), engines.rareHeld(texts, keep = true))
        assertEquals(emptySet<String>(), engines.rareHeld(texts, keep = false))
        assertEquals("no texts sent", 0, asked)
        assertEquals("asked once", 1, fake.calls.count { it == "rareHoldsNone" })
        none = false
        engines.reload()
        assertEquals(setOf("鿏"), engines.rareHeld(texts, keep = true))
        assertEquals(1, asked)
        none = true
        engines.settings = SETTINGS.copy(pageSize = SETTINGS.pageSize + 1)
        assertEquals(emptySet<String>(), engines.rareHeld(texts, keep = true))
        assertEquals("settings ask again", 3, fake.calls.count { it == "rareHoldsNone" })
    }

    @Test
    fun aCommitsContextIsReadBetweenKeysASliceAtATime() {
        val queued = ArrayList<Runnable>()
        var left = 2
        val snapshot = RsSnapshot("你", "", emptyList(), 0, false, false, true, false, emptyList(), 0, 0, false, "", emptyList(), 0, emptyList(), 0, -1, false, emptyList(), false, -1, false, 0, emptyList())
        val fake = Fake(mutableMapOf("onEvent" to { _ -> snapshot }, "readAhead" to { _ -> --left > 0 }))
        val engines = RustEngines(parts(between = { queued += it }), fake.open)
        queued.removeAt(0).run()
        assertEquals("the start's warm up, done in one piece", 0, queued.size)
        engines.onEvent("pinyin", EngineEvent.CHAR, 'a'.code)
        engines.onEvent("pinyin", EngineEvent.CHAR, 'a'.code)
        assertEquals("one queued at a time", 1, queued.size)
        queued.removeAt(0).run()
        assertEquals("more left: queued again", 1, queued.size)
        queued.removeAt(0).run()
        assertEquals(0, queued.size)
        assertEquals(2, fake.calls.count { it == "readAhead" })
    }

    @Test
    fun theStartsWarmUpRunsBetweenKeysAPieceAtATimeTillNoneIsLeft() {
        val queued = ArrayList<Runnable>()
        var left = 3
        val fake = Fake(mutableMapOf("warmUp" to { _ -> --left > 0 }))
        RustEngines(parts(between = { queued += it }), fake.open)
        while (queued.isNotEmpty()) queued.removeAt(0).run()
        assertEquals(3, fake.calls.count { it == "warmUp" })
        val failing = Fake(mutableMapOf("warmUp" to { _ -> throw EngineException.Closed() }))
        RustEngines(parts(between = { queued += it }), failing.open)
        queued.removeAt(0).run()
        assertEquals("a warm up that throws is left to the first need", 0, queued.size)
        RustEngines(parts(between = { throw RejectedExecutionException("stopped") }), Fake().open)
    }

    @Test
    fun aFieldsStartQueuesAWarmUpOnceTillItRuns() {
        val queued = ArrayList<Runnable>()
        val fake = Fake(mutableMapOf("context" to { _ -> false }, "readAhead" to { _ -> false }))
        val engines = RustEngines(parts(between = { queued += it }), fake.open)
        while (queued.isNotEmpty()) queued.removeAt(0).run()
        engines.context("stroke", "", learning = true)
        engines.context("stroke", "", learning = true)
        assertEquals("a read ahead and a warm up, each queued once", 2, queued.size)
        while (queued.isNotEmpty()) queued.removeAt(0).run()
        assertEquals("the start's and the fields'", 2, fake.calls.count { it == "warmUp" })
        // run out for this input method: each later context crosses for its read ahead only
        engines.context("stroke", "", learning = true)
        assertEquals(1, queued.size)
        while (queued.isNotEmpty()) queued.removeAt(0).run()
        engines.context("pinyin", "", learning = true)
        assertEquals("another input method warms its own", 2, queued.size)
        while (queued.isNotEmpty()) queued.removeAt(0).run()
        engines.settings = SETTINGS.copy(pageSize = 7)
        engines.context("stroke", "", learning = true)
        assertEquals("other settings, other models to warm", 2, queued.size)
    }

    @Test
    fun wordsImportedRestoredOrDeletedAreWarmedAgain() {
        val queued = ArrayList<Runnable>()
        val fake = Fake(
            mutableMapOf(
                "context" to { _ -> false }, "readAhead" to { _ -> false }, "restoreImport" to { _ -> true },
                "learning" to { _ -> RsLearningResult.Done(0) },
                "importWords" to { _ -> RsImported(1uL, 0uL, 0uL, 0uL, 1uL) },
            ),
        )
        val engines = RustEngines(parts(between = { queued += it }), fake.open)
        fun warmedByAField(): Int {
            val before = fake.calls.count { it == "warmUp" }
            engines.context("pinyin", "", learning = true)
            while (queued.isNotEmpty()) queued.removeAt(0).run()
            return fake.calls.count { it == "warmUp" } - before
        }
        while (queued.isNotEmpty()) queued.removeAt(0).run()
        assertEquals("the first field", 1, warmedByAField())
        assertEquals(0, warmedByAField())
        val acts = listOf<Pair<String, () -> Unit>>(
            "imported" to { engines.importWords(sequenceOf("你好 ni'hao"), "a.txt") },
            "taken back" to { engines.dropImport(1) },
            "put back" to { engines.restoreImport(1) },
            "cleared" to { engines.learning(null, LearningOp.ClearLearned(all = false)) },
            "deleted" to { engines.removeWords(emptyList()) },
        )
        for ((what, act) in acts) {
            act()
            assertEquals(what, 1, warmedByAField())
            assertEquals(what, 0, warmedByAField())
        }
    }

    // the main thread's close lets the handle go while slices are still queued on the engine's thread
    @Test
    fun slicesQueuedBeforeTheHandleWentRunNoDoor() {
        val queued = ArrayList<Runnable>()
        val fake = Fake(mutableMapOf("context" to { _ -> false }))
        val engines = RustEngines(parts(between = { queued += it }), fake.open)
        while (queued.isNotEmpty()) queued.removeAt(0).run()
        engines.context("stroke", "", learning = true)
        assertEquals(2, queued.size)
        engines.close()
        assertTrue(engines.awaitWrites(0))
        val before = fake.calls.size
        while (queued.isNotEmpty()) queued.removeAt(0).run()
        assertEquals("no door of a freed handle", fake.calls.subList(0, before), fake.calls)
        assertEquals("nothing queued again", 0, queued.size)
    }

    @Test
    fun theDoorsThatMayRunTheModelRunWithinThePinAndNoOtherDoes() {
        var depth = 0
        val pin = object : CorePin {
            override fun <T> run(block: () -> T): T {
                depth++
                try {
                    return block()
                } finally {
                    depth--
                }
            }
        }
        val inPin = LinkedHashMap<String, Boolean>()
        val snapshot = RsSnapshot("你", "", emptyList(), 0, false, false, true, false, emptyList(), 0, 0, false, "", emptyList(), 0, emptyList(), 0, -1, false, emptyList(), false, -1, false, 0, emptyList())
        fun seen(name: String, answer: Any?): (Array<Any?>) -> Any? = { _ -> inPin[name] = depth > 0; answer }
        val fake = Fake(
            mutableMapOf(
                "onEvent" to seen("onEvent", snapshot), "readAhead" to seen("readAhead", false), "context" to seen("context", true),
                "ink" to seen("ink", Unit), "inkSent" to seen("inkSent", Unit), "glide" to seen("glide", null),
                "candidates" to seen("candidates", emptyList<Any>()), "warmUp" to seen("warmUp", false),
            ),
        )
        val engines = RustEngines(RustEngines.Parts(open = { Opened.Missing(it) }, clock = CLOCK, between = { it.run() }, pin = pin), fake.open)
        engines.onEvent("pinyin", EngineEvent.CHAR, 'a'.code)
        engines.context("pinyin", "", learning = true, cleared = false, started = true, after = null, selected = false, said = false)
        val ink = Action.Ink(3, InkReading(listOf("一"), doubleArrayOf(0.5)))
        engines.ink(ink, true, "pinyin")
        engines.inkSent(ink, "pinyin")
        engines.glide("pinyin", Glide(floatArrayOf(1f, 2f), GlideLayout(listOf('a' to (0.5f to 1.5f)))))
        engines.candidates("pinyin", 0, 5)
        assertEquals(
            mapOf("warmUp" to true, "onEvent" to true, "readAhead" to true, "context" to true, "ink" to true, "inkSent" to true, "glide" to true, "candidates" to false),
            inPin,
        )
        assertEquals(0, depth)
    }

    // ---- the doors over the real binding, on the made-up data the Rust engine's own tests type on

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val files = File(parity, "engine/files")

    private fun fileOf(path: String) = if (path == InputMethodCatalog.PINYIN_DATA) File(parity, "fixture.data") else File(files, path)

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    private fun opened(path: String): Opened {
        val file = fileOf(path)
        if (!file.isFile) return Opened.Missing("no $path")
        val fd = libc.open(file.path, 0)
        if (fd < 0) return Opened.Missing("$path did not open")
        return Opened.Region(fd, 0u, file.length().toULong())
    }

    private fun rust(userDir: File?, open: (String) -> Opened = ::opened) =
        RustEngines(RustEngines.Parts(open = open, userDir = userDir, clock = CLOCK, background = false)).also { it.settings = SETTINGS }

    private fun org.fcitx.fcitx5.android.engine.runtime.EngineDoors.typed(keys: String): List<String> {
        make(PINYIN)
        for (c in keys) onEvent(PINYIN, EngineEvent.CHAR, c.code)
        return candidates(PINYIN, 0, 10).map { it.text }
    }

    @Test
    fun theDoorsAnswerAndTheWritesAreWaitedFor() {
        val dir = Files.createTempDirectory("rust-engines").toFile()
        try {
            val rust = rust(dir)
            t += rust.typed("nihao")
            t += rust.offers(PINYIN, 1)
            t += rust.onEvent(PINYIN, EngineEvent.PICK, 2).commit
            t += rust.typed("nihao")
            t += rust.userWordCounts()
            t += rust.pinyinOf("你好")
            t += rust.useHabits
            var offThread: Throwable? = null
            Thread { offThread = runCatching { rust.candidates(PINYIN, 0, 1) }.exceptionOrNull() }.apply { start(); join() }
            assertTrue("$offThread", offThread?.cause is EngineException.OffThread)
            rust.close()
            assertTrue(rust.awaitWrites(5_000))
        } finally {
            dir.deleteRecursively()
        }
    }

    // 繁體's long press as the host makes it: each text shown asks the engine's blocks first (ChineseConverter.kept)
    private fun org.fcitx.fcitx5.android.engine.runtime.EngineDoors.pressedUnderTraditional(): List<Any?> {
        val first = typed("ni").first()
        val shown: (String) -> String = { t -> if (withheld(t)) t else "$t*" }
        val menu = learning(PINYIN, LearningOp.Menu(0, "$first*"), shown) { _, _, _ -> true }
        val card = card(PINYIN, 0, "$first*", false, shown)
        val block = learning(PINYIN, LearningOp.Block(0, first), shown) { event, index, _ -> onEvent(PINYIN, event, index).handled }
        return listOf(menu, card, block is LearningResult.Done, typed("ni"))
    }

    @Test
    fun aLongPressUnderTraditionalReachesTheDoorsFromItsShownText() {
        val rust = rust(null)
        val expected = rust.pressedUnderTraditional()
        assertTrue("$expected", expected[0] is LearningResult.Menu && expected[1] != null && expected[2] == true)
        t += expected
        rust.close()
    }

    @Test
    fun anUnusablePackIsThrownAsTheAppTellsIt() {
        val rust = RustEngines(
            RustEngines.Parts(
                open = { if (it == InputMethodCatalog.PINYIN_DATA) Opened.Unavailable("text", "Missing") else opened(it) },
                clock = CLOCK, background = false, packUnavailable = { kind, status -> FileNotFoundException("$kind:$status") },
            ),
        )
        // its settings taken all the same
        rust.settings = SETTINGS.copy(pageSize = 5)
        rust.useHabits = false
        val thrown = runCatching { rust.make(PINYIN) }.exceptionOrNull()
        assertEquals("text:Missing", thrown?.message)
        // the app tells every engine these as it is made
        assertEquals(false, rust.useHabits)
        assertEquals(BackupResult(), rust.learning(null, BackupOp.SetAuto(true)))
        // posted by the service outside the keys' latches, where a throw would end the process: nothing to end without data
        rust.voiceSaid("你好", null, hinted = false)
        rust.voiceEditsEnd()
        rust.close()
    }

    private companion object {
        // what the binding answers where a test names nothing: a null would not unbox
        val DEFAULTS = mapOf<String, Any>("panics" to 0, "busy" to 0L, "kernel" to "PORTABLE", "awaitWrites" to true, "warmUp" to false, "rareHoldsNone" to false, "broken" to false)
        const val PINYIN = InputMethodCatalog.PINYIN
        val SETTINGS = EngineSettings(modelLevel = ModelLevel.LOW)
        val libc: LibC = Native.load("c", LibC::class.java)
        val CLOCK = object : Clock {
            override fun now() = 1_765_000_000_000L
            override fun offset(at: Long) = 8 * 3_600_000
            override fun uptimeMillis() = 1000L
        }
    }
}
