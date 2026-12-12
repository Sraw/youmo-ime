/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.EnginesHost
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import java.io.File
import java.io.FileNotFoundException
import java.nio.ByteBuffer
import java.util.concurrent.Executor

/**
 * The Kotlin host and engines over [parity]'s fixture (lib/engine-rs/parity), ink sent to them as the app does, and the
 * field they type in: the Rust keyboards' handwriting is held to it.
 */
class InkHost(parity: File) : AutoCloseable {
    val fixture: ByteArray = File(parity, "fixture.data").readBytes()
    private val files = File(parity, "engine/files")
    private val clock = VirtualHostClock(1_800_000_000_000)
    private var made: Engines? = null
    private val engines get() = made!!
    private lateinit var core: HostCore
    private var wrote = false

    var field = ""
        private set
    var preedit = ""
        private set
    var page = emptyList<String>()
        private set

    val im get() = core.currentInputMethod()
    val ended get() = engines.inkEnded
    val words get() = engines.userWords(UserWord.Kind.LEARNED).map { "${it.text} ${it.pinyin}" }.sorted()

    override fun close() = made?.close() ?: Unit

    /** Nothing typed or learned yet. */
    fun new() {
        close()
        val here = Executor { it.run() }
        val blobs = Blobs {
            when (it) {
                InputMethodCatalog.PINYIN_DATA -> ByteBuffer.wrap(fixture)
                in CODED -> ByteBuffer.wrap(File(files, it).readBytes())
                else -> throw FileNotFoundException(it)
            }
        }
        val engines = Engines(blobs, null, warmUps = here, contextReads = here, clock = clock, background = here, offHostThread = null)
        made = engines
        val marks = ChineseModules(ModuleInputs(PunctuationProfile.parse(", ，\n. 。\n")))
        core = HostCore(EnginesHost(engines), clock, testProfile(), firstRun = true, showInputMethodInformation = false, modules = marks::build)
        core.configure(EngineOptions())
        core.setInputMethods(InputMethodCatalog.LISTED.map { it.name })
        core.setCandidatePagingMode(1)
        field = ""
        preedit = ""
        page = emptyList()
        wrote = false
        core.events += HostEvents(::heard)
        core.activate(1)
        core.focus(true)
    }

    private fun heard(e: HostEvent) {
        when (e) {
            is HostEvent.Commit -> put(e.text)
            is HostEvent.DeleteSurrounding -> repeat(e.before) { delete() }
            is HostEvent.Key -> when (e.sym) {
                KeySyms.BACKSPACE -> delete()
                KeySyms.RETURN -> put("\n")
                KeySyms.PAGE_UP, KeySyms.PAGE_DOWN -> Unit
                else -> if (e.unicode != 0) put(Character.toString(e.unicode))
            }
            is HostEvent.InputPanel -> preedit = e.preedit.toString()
            is HostEvent.Paged -> page = e.candidates.map { it.text }
            else -> Unit
        }
    }

    private fun put(text: String) {
        field += text
        if (text.isNotEmpty()) wrote = true
    }

    private fun delete() {
        if (field.isNotEmpty()) field = field.dropLast(Character.charCount(field.codePointBefore(field.length)))
    }

    /** Before each of what follows, as the field is now. */
    fun learning(on: Boolean) = core.setCapabilities(if (on) 0 else Capability.SENSITIVE)

    fun key(sym: Int, payload: Action? = null) = core.sendKey(Key(sym, KeyStates.VIRTUAL), virtual = true, payload = payload)

    /** The nine keys' [digit]. */
    fun nine(digit: Char) = key(UNICODE + Keyboard.PINYIN_NINE.first + (digit - '0'))

    // contract: the app's EngineBridge.sendInk, whose order this keeps (make, ink, the Ink key, inkSent) without its latches,
    // as no engine here fails; TypistInkParityTest holds Rust to this copy, so a change there is made here too
    fun ink(ink: Action.Ink) {
        val im = im
        if (!InputMethodCatalog.writesOnKeys(im)) return
        engines.make(im)
        engines.ink(ink, true, im)
        key(UNICODE + Keyboard.INK, ink)
        engines.inkSent(ink, im)
    }

    /** Quick input, open for [block]: the keys are its own, and a ⌫ over nothing typed leaves it. */
    fun quickInput(block: () -> Unit) {
        core.triggerQuickPhrase()
        block()
        key(KeySyms.BACKSPACE)
    }

    fun pick(index: Int) = core.select(index, "")

    /** Of the whole list. */
    fun pickAt(index: Int) {
        core.setCandidatePagingMode(0)
        core.select(index, "")
        core.setCandidatePagingMode(1)
    }

    /** The cursor put back by [back] characters. */
    fun moved(back: Int, learning: Boolean) {
        core.reset(drop = true)
        repeat(back) { delete() }
        told(learning, started = false)
    }

    fun newField(learning: Boolean) {
        core.reset(drop = true)
        field = ""
        wrote = false
        told(learning, started = true)
    }

    private fun told(learning: Boolean, started: Boolean) {
        val im = im.takeIf { it != InputMethodCatalog.ENGLISH }.orEmpty()
        val cleared = field.isEmpty() && wrote
        wrote = field.isNotEmpty()
        engines.context(im, field, learning, cleared = cleared, started = started, said = true)
    }

    fun switch(im: String) = core.setCurrentInputMethod(im)

    private companion object {
        // 笔画's and 五笔's alone, as the Rust tests' packs have: no emoji, no English words
        val CODED = setOf("engine/stroke.data", "engine/table/wbx.data")
    }
}
