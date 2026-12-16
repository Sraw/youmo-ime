/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.handwriting

import org.fcitx.fcitx5.android.debug.TestRustDoors
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.rs.HostOut
import org.fcitx.fcitx5.android.engine.rs.HostTold
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.rs.RustHostDoor
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostSetup
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleFiles
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleInputs
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.Capability
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.KeySyms
import java.io.File
import java.io.FileNotFoundException
import java.nio.ByteBuffer

/**
 * The host and engines over [parity]'s fixture (lib/engine-rs/parity), ink sent to them as the app does, and the field
 * they type in.
 */
class InkHost(parity: File) : AutoCloseable {
    private val fixture = File(parity, "fixture.data").readBytes()
    private val files = File(parity, "engine/files")
    private var made: RustEngines? = null
    private val engines get() = made!!
    private lateinit var core: RustHostDoor

    var field = ""
        private set
    var preedit = ""
        private set
    var page = emptyList<String>()
        private set

    val im get() = core.currentInputMethod()
    val ended get() = engines.inkEnded
    val words get() = engines.userWords(UserWord.Kind.LEARNED).map { "${it.text} ${it.pinyin}" }.sorted()

    override fun close() {
        if (made == null) return
        core.close()
        engines.close()
    }

    /** Nothing typed or learned yet. */
    fun new() {
        close()
        val blobs = Blobs {
            when (it) {
                InputMethodCatalog.PINYIN_DATA -> ByteBuffer.wrap(fixture)
                in CODED -> ByteBuffer.wrap(File(files, it).readBytes())
                else -> throw FileNotFoundException(it)
            }
        }
        made = TestRustDoors.engines(blobs)
        val marks = RsModuleFiles(", ，\n. 。\n", true, false, false, emptyList(), emptyList(), emptyList(), emptyList())
        core = RustHostDoor.open(engines, RsHostSetup(null, true, false, "HIGH", null), RsModuleInputs(marks, null, background = false)).first
        tell { core.configure(EngineOptions().text()) }
        tell { core.enter { setInputMethods(it, InputMethodCatalog.LISTED.map { im -> im.name }) } }
        paging(1)
        field = ""
        preedit = ""
        page = emptyList()
        tell { core.enter { activate(it, 1) } }
        tell { core.enter { focus(it, true) } }
    }

    private fun tell(entry: () -> HostOut) = entry().told.forEach { if (it is HostTold.Event) heard(it.event) }

    private fun paging(mode: Int) = tell { core.enter { setCandidatePagingMode(it, mode) } }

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
    }

    private fun delete() {
        if (field.isNotEmpty()) field = field.dropLast(Character.charCount(field.codePointBefore(field.length)))
    }

    /** Before each of what follows, as the field is now. */
    fun learning(on: Boolean) = tell { core.enter { setCapabilities(it, if (on) 0 else Capability.SENSITIVE) } }

    fun key(sym: Int, payload: Action? = null) = tell { core.sendKey(sym, 0, up = false, virtual = true, timestamp = -1, payload) }

    // contract: the app's EngineBridge.sendInk, whose order this keeps (make, ink, the Ink key, inkSent) without its latches,
    // as no engine here fails: a change there is made here too
    fun ink(ink: Action.Ink) {
        val im = im
        if (!InputMethodCatalog.writesOnKeys(im)) return
        engines.make(im)
        engines.ink(ink, true, im)
        key(UNICODE + Keyboard.INK, ink)
        engines.inkSent(ink, im)
    }

    fun newField(learning: Boolean) {
        tell { core.enter { reset(it, true) } }
        field = ""
        engines.context(im.takeIf { it != InputMethodCatalog.ENGLISH }.orEmpty(), field, learning, cleared = false, started = true, said = true)
    }

    fun switch(im: String) = tell { core.enter { setCurrentInputMethod(it, im) } }

    private companion object {
        const val UNICODE = 0x01000000

        // 笔画's and 五笔's alone, as the Rust tests' packs have: no emoji, no English words
        val CODED = setOf("engine/stroke.data", "engine/table/wbx.data")
    }
}
