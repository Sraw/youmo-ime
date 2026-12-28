/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.HostOut
import org.fcitx.fcitx5.android.engine.rs.ffi.InternalException
import org.fcitx.fcitx5.android.engine.rs.RustHostDoor
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.CandidateEntry
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.host.Retyping
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.host.Profile
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.host.StatusEntry
import timber.log.Timber

/**
 * What [KotlinHost] asks of the host, on its thread: the Rust host ([Rust]), or none where the engine's library did not
 * load ([Empty]).
 */
internal interface HostSeam {
    fun sendKey(sym: Int, states: Int, up: Boolean, virtual: Boolean, timestamp: Int, payload: Action?): Boolean
    fun commitCode()
    fun syncOwnKeys(bridge: EngineBridge, own: List<String>?)
    fun select(index: Int, text: String?): Boolean
    fun commitFirst()
    fun isEmpty(): Boolean
    fun reset(drop: Boolean)
    fun dropPredictions(): Boolean
    fun orderNoticeDue(): Boolean
    fun orderNoticeTold()
    fun clearTyped(keyboard: (im: String) -> Any?): Retyping?
    fun retype(typing: Retyping, keyboard: Any?): Boolean
    fun moveCursor(position: Int)
    fun tapCode(position: Int)
    fun enabled(): List<String>
    fun setInputMethods(list: List<String>)
    fun toggle()
    fun setCurrentInputMethod(im: String)
    fun switchInputMethod(im: String)
    fun enumerate(forward: Boolean)
    fun currentInputMethod(): String
    fun triggerQuickPhrase()
    fun quickPhraseAt(index: Int): QuickPhraseBook.Found?
    fun quickListFolders(): List<String>
    fun quickListRows(folder: String): List<Int>
    fun triggerUnicode()
    fun focus(focus: Boolean)
    fun focusOutIn()
    fun activate(uid: Int)
    fun deactivate(uid: Int)
    fun setCapabilities(flags: Long)
    fun statusArea(): List<StatusEntry>
    fun activateAction(id: Int)
    fun candidates(offset: Int, limit: Int): List<CandidateEntry>
    fun candidateNow(index: Int): String?
    fun candidateActions(index: Int): List<Pair<Int, String>>
    fun triggerCandidateAction(index: Int, id: Int, text: String)
    fun setCandidatePagingMode(mode: Int)
    fun offsetCandidatePage(delta: Int)
    fun actOnCandidate(index: Int, id: Int, text: String): Boolean
    fun shownText(text: String): String
    /** [standIn]: not the user's, whose file did not read or cannot yet: the engine moves no old table order by them. */
    fun configure(options: EngineOptions, standIn: Boolean)
    fun punctuationKeys(): Map<String, String>
    fun startPunctuationKeys(): Map<String, String>
    fun chinesePunctuationKeys(): Map<String, String>

    /** A module's file's text to write, merged over [old]; null if it has none. */
    fun conf(path: String, old: String?): String?

    /** Before the engine's close. */
    fun close()

    /**
     * [told] handles what each entry told and answers its answer. The host's door refusing (closed, reentered, its own
     * panic) is logged and answered as [Empty] answers: HostApi's callers expect no throw.
     */
    class Rust(val door: RustHostDoor, private val defaultGroup: String, private val told: (HostOut) -> Boolean) : HostSeam {
        // the Rust host keeps what 清除 dropped: the app holds this stand-in for it
        private var cleared: Pair<Retyping, org.fcitx.fcitx5.android.engine.rs.ffi.RsRetyping>? = null

        internal inline fun <T> guard(or: T, f: () -> T): T = try {
            f()
        } catch (e: EngineException) {
            refused(e, or)
        } catch (e: InternalException) {
            refused(e, or)
        }

        internal fun <T> refused(e: Exception, or: T): T {
            Timber.e(e, "the Rust host refused")
            return or
        }

        private inline fun entry(f: () -> HostOut) = guard(false) { told(f()) }

        override fun sendKey(sym: Int, states: Int, up: Boolean, virtual: Boolean, timestamp: Int, payload: Action?) =
            entry { door.sendKey(sym, states, up, virtual, timestamp, payload) }
        override fun commitCode() {
            entry { door.enterPinned { commitCode(it) } }
        }
        override fun syncOwnKeys(bridge: EngineBridge, own: List<String>?) = guard(Unit) { bridge.syncOwnKeys(own) { told(door.setOwnKeys(it)) } }
        override fun select(index: Int, text: String?) = entry { door.enterPinned { select(it, index, text.orEmpty()) } }
        override fun commitFirst() {
            entry { door.enterPinned { commitFirst(it) } }
        }
        override fun isEmpty() = guard(true) { door.isEmpty() }
        override fun reset(drop: Boolean) {
            entry { door.enter { reset(it, drop) } }
        }
        override fun dropPredictions() = entry { door.enter { dropPredictions(it) } }
        override fun orderNoticeDue() = entry { door.enter { orderNoticeDue(it) } }
        override fun orderNoticeTold() {
            entry { door.enter { orderNoticeTold(it) } }
        }
        override fun clearTyped(keyboard: (im: String) -> Any?): Retyping? = guard(null) {
            val im = door.currentInputMethod()
            val on = keyboard(im)
            val (typing, out) = door.clearTyped(on?.toString())
            told(out)
            // keys: only whether they were kept back (null) or not (empty), never read as the keys: those stay in the Rust host
            typing?.let { Retyping(it.im, typable = it.keys != null, keyboard = on) }
                .also { cleared = it?.let { r -> r to typing!! } }
        }
        override fun retype(typing: Retyping, keyboard: Any?): Boolean {
            val kept = cleared?.takeIf { it.first === typing }?.second ?: return false
            return entry { door.retype(kept, keyboard?.toString()) }
        }
        override fun moveCursor(position: Int) {
            entry { door.enterPinned { moveCursor(it, position) } }
        }
        override fun tapCode(position: Int) {
            entry { door.enterPinned { tapCode(it, position) } }
        }
        override fun enabled(): List<String> =
            guard(emptyList()) { Profile.load(door.profile(), KotlinHost.available, defaultGroup).currentGroup().inputMethods }
        override fun setInputMethods(list: List<String>) {
            entry { door.enter { setInputMethods(it, list) } }
        }
        override fun toggle() {
            entry { door.enter { toggle(it) } }
        }
        override fun setCurrentInputMethod(im: String) {
            entry { door.enter { setCurrentInputMethod(it, im) } }
        }
        override fun switchInputMethod(im: String) {
            entry { door.enter { switchInputMethod(it, im) } }
        }
        override fun enumerate(forward: Boolean) {
            entry { door.enter { enumerate(it, forward) } }
        }
        override fun currentInputMethod() = guard("") { door.currentInputMethod() }
        override fun triggerQuickPhrase() {
            entry { door.enter { triggerQuickPhrase(it) } }
        }
        override fun quickPhraseAt(index: Int) = guard(null) { door.quickPhraseAt(index) }
        override fun quickListFolders() = guard(emptyList()) { door.quickListFolders() }
        override fun quickListRows(folder: String) = guard(emptyList()) { door.quickListRows(folder) }
        override fun triggerUnicode() {
            entry { door.enter { triggerUnicode(it) } }
        }
        override fun focus(focus: Boolean) {
            entry { door.enter { focus(it, focus) } }
        }
        override fun focusOutIn() {
            entry { door.enter { focusOutIn(it) } }
        }
        override fun activate(uid: Int) {
            entry { door.enter { activate(it, uid) } }
        }
        override fun deactivate(uid: Int) {
            entry { door.enter { deactivate(it, uid) } }
        }
        override fun setCapabilities(flags: Long) {
            entry { door.enter { setCapabilities(it, flags) } }
        }
        override fun statusArea() = guard(emptyList()) { door.statusArea() }
        override fun activateAction(id: Int) {
            entry { door.enter { activateAction(it, id) } }
        }
        override fun candidates(offset: Int, limit: Int) = guard(emptyList()) { door.candidates(offset, limit) }
        override fun candidateNow(index: Int) = guard(null) { door.candidateNow(index) }
        override fun candidateActions(index: Int) = guard(emptyList()) { door.candidateActions(index) }
        override fun triggerCandidateAction(index: Int, id: Int, text: String) {
            entry { door.enterPinned { triggerCandidateAction(it, index, id, text) } }
        }
        override fun setCandidatePagingMode(mode: Int) {
            entry { door.enter { setCandidatePagingMode(it, mode) } }
        }
        override fun offsetCandidatePage(delta: Int) {
            entry { door.enterPinned { offsetCandidatePage(it, delta) } }
        }
        override fun actOnCandidate(index: Int, id: Int, text: String) = entry { door.enterPinned { actOnCandidate(it, index, id, text) } }
        override fun shownText(text: String) = guard(text) { door.shownText(text) }
        override fun configure(options: EngineOptions, standIn: Boolean) {
            // unpinned though a reading shown on or off decodes again: settings sent may start the engine-model thread
            entry { door.configure(options.text(), standIn) }
        }
        override fun punctuationKeys() = guard(emptyMap()) { door.punctuationKeys() }
        override fun startPunctuationKeys() = guard(emptyMap()) { door.startPunctuationKeys() }
        override fun chinesePunctuationKeys() = guard(emptyMap()) { door.chinesePunctuationKeys() }
        override fun conf(path: String, old: String?) = guard(null) { door.conf(path, old) }

        /** Throws where the host's close does, the door let go all the same ([RustHostDoor.close]): the caller's to log. */
        override fun close() {
            cleared = null
            door.close()
        }
    }

    /** No engine library: every key handed back as it came, nothing typed, the keyboard told by [EngineBridge]. */
    class Empty(private val emit: (HostEvent) -> Unit) : HostSeam {
        override fun sendKey(sym: Int, states: Int, up: Boolean, virtual: Boolean, timestamp: Int, payload: Action?): Boolean {
            emit(HostEvent.Key(sym, states, KeySyms.toUnicode(sym), up, timestamp))
            return false
        }
        override fun commitCode() = Unit
        override fun syncOwnKeys(bridge: EngineBridge, own: List<String>?) = Unit
        override fun select(index: Int, text: String?) = false
        override fun commitFirst() = Unit
        override fun isEmpty() = true
        override fun reset(drop: Boolean) = Unit
        override fun dropPredictions() = false
        override fun orderNoticeDue() = false
        override fun orderNoticeTold() = Unit
        override fun clearTyped(keyboard: (im: String) -> Any?): Retyping? = null
        override fun retype(typing: Retyping, keyboard: Any?) = false
        override fun moveCursor(position: Int) = Unit
        override fun tapCode(position: Int) = Unit
        override fun enabled() = emptyList<String>()
        override fun setInputMethods(list: List<String>) = Unit
        override fun toggle() = Unit
        override fun setCurrentInputMethod(im: String) = Unit
        override fun switchInputMethod(im: String) = Unit
        override fun enumerate(forward: Boolean) = Unit
        override fun currentInputMethod() = ""
        override fun triggerQuickPhrase() = Unit
        override fun quickPhraseAt(index: Int): QuickPhraseBook.Found? = null
        override fun quickListFolders() = emptyList<String>()
        override fun quickListRows(folder: String) = emptyList<Int>()
        override fun triggerUnicode() = Unit
        override fun focus(focus: Boolean) = Unit
        override fun focusOutIn() = Unit
        override fun activate(uid: Int) = Unit
        override fun deactivate(uid: Int) = Unit
        override fun setCapabilities(flags: Long) = Unit
        override fun statusArea() = emptyList<StatusEntry>()
        override fun activateAction(id: Int) = Unit
        override fun candidates(offset: Int, limit: Int) = emptyList<CandidateEntry>()
        override fun candidateNow(index: Int): String? = null
        override fun candidateActions(index: Int) = emptyList<Pair<Int, String>>()
        override fun triggerCandidateAction(index: Int, id: Int, text: String) = Unit
        override fun setCandidatePagingMode(mode: Int) = Unit
        override fun offsetCandidatePage(delta: Int) = Unit
        override fun actOnCandidate(index: Int, id: Int, text: String) = false
        override fun shownText(text: String) = text
        override fun configure(options: EngineOptions, standIn: Boolean) = Unit
        override fun punctuationKeys() = emptyMap<String, String>()
        override fun startPunctuationKeys() = emptyMap<String, String>()
        override fun chinesePunctuationKeys() = emptyMap<String, String>()
        override fun conf(path: String, old: String?): String? = null
        override fun close() = Unit
    }
}
