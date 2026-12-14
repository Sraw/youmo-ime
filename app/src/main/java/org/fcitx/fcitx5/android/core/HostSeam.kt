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
import org.fcitx.fcitx5.android.host.ChineseModules
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.host.HostCore
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.Key
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.host.Profile
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.host.StatusEntry
import timber.log.Timber

/**
 * What [KotlinHost] asks of the host, on its thread: the Rust host in the app ([Rust]), Kotlin's [HostCore] only for a
 * scripted engine's tests ([Core]), none where the engine's library did not load ([Empty]).
 */
internal interface HostSeam {
    fun sendKey(sym: Int, states: Int, up: Boolean, virtual: Boolean, timestamp: Int, payload: Action?): Boolean
    fun commitCode()
    fun syncOwnKeys(bridge: EngineBridge, own: List<String>?)
    fun select(index: Int, text: String?): Boolean
    fun isEmpty(): Boolean
    fun reset(drop: Boolean)
    fun dropPredictions(): Boolean
    fun clearTyped(keyboard: (im: String) -> Any?): HostCore.Retyping?
    fun retype(typing: HostCore.Retyping, keyboard: Any?): Boolean
    fun moveCursor(position: Int)
    fun enabled(): List<String>
    fun setInputMethods(list: List<String>)
    fun toggle()
    fun setCurrentInputMethod(im: String)
    fun switchInputMethod(im: String)
    fun enumerate(forward: Boolean)
    fun currentInputMethod(): String
    fun triggerQuickPhrase()
    fun quickPhraseAt(index: Int): QuickPhraseBook.Found?
    fun triggerUnicode()
    fun focus(focus: Boolean)
    fun focusOutIn()
    fun activate(uid: Int)
    fun deactivate(uid: Int)
    fun setCapabilities(flags: Long)
    fun statusArea(): List<StatusEntry>
    fun activateAction(id: Int)
    fun candidates(offset: Int, limit: Int): List<CandidateEntry>
    fun candidateActions(index: Int): List<Pair<Int, String>>
    fun triggerCandidateAction(index: Int, id: Int, text: String)
    fun setCandidatePagingMode(mode: Int)
    fun offsetCandidatePage(delta: Int)
    fun actOnCandidate(index: Int, id: Int, text: String): Boolean
    fun shownText(text: String): String
    fun configure(options: EngineOptions)
    fun punctuationKeys(): Map<String, String>
    fun startPunctuationKeys(): Map<String, String>

    /** A module's file's text to write, merged over [old]; null if it has none. */
    fun conf(path: String, old: String?): String?

    /** Before the engine's close. */
    fun close()

    class Core(val core: HostCore, val modules: ChineseModules?) : HostSeam {
        override fun sendKey(sym: Int, states: Int, up: Boolean, virtual: Boolean, timestamp: Int, payload: Action?) =
            core.sendKey(Key(sym, states), release = up, virtual = virtual, timestamp = timestamp, payload = payload)
        override fun commitCode() {
            core.commitCode()
        }
        override fun syncOwnKeys(bridge: EngineBridge, own: List<String>?) = bridge.syncOwnKeys(own)
        override fun select(index: Int, text: String?) = core.select(index, text)
        override fun isEmpty() = core.isEmpty()
        override fun reset(drop: Boolean) = core.reset(drop)
        override fun dropPredictions() = core.dropPredictions()
        override fun clearTyped(keyboard: (im: String) -> Any?) = core.clearTyped(keyboard)
        override fun retype(typing: HostCore.Retyping, keyboard: Any?) = core.retype(typing, keyboard)
        override fun moveCursor(position: Int) = core.moveCursor(position)
        override fun enabled() = core.contexts.group.inputMethods
        override fun setInputMethods(list: List<String>) = core.setInputMethods(list)
        override fun toggle() = core.toggle()
        override fun setCurrentInputMethod(im: String) = core.setCurrentInputMethod(im)
        override fun switchInputMethod(im: String) = core.switchInputMethod(im)
        override fun enumerate(forward: Boolean) = core.enumerate(forward)
        override fun currentInputMethod() = core.currentInputMethod()
        override fun triggerQuickPhrase() {
            core.triggerQuickPhrase()
        }
        override fun quickPhraseAt(index: Int) = core.quickPhraseAt(index)
        override fun triggerUnicode() {
            core.triggerUnicode()
        }
        override fun focus(focus: Boolean) = core.focus(focus)
        override fun focusOutIn() = core.focusOutIn()
        override fun activate(uid: Int) = core.activate(uid)
        override fun deactivate(uid: Int) = core.deactivate(uid)
        override fun setCapabilities(flags: Long) {
            core.setCapabilities(flags)
        }
        override fun statusArea() = core.statusArea()
        override fun activateAction(id: Int) {
            core.activateAction(id)
        }
        override fun candidates(offset: Int, limit: Int) = core.candidates(offset, limit)
        override fun candidateActions(index: Int) = core.candidateActions(index).map { it.id to it.text }
        override fun triggerCandidateAction(index: Int, id: Int, text: String) = core.triggerCandidateAction(index, id, text)
        override fun setCandidatePagingMode(mode: Int) = core.setCandidatePagingMode(mode)
        override fun offsetCandidatePage(delta: Int) = core.offsetCandidatePage(delta)
        override fun actOnCandidate(index: Int, id: Int, text: String) = core.actOnCandidate(index, id, text)
        override fun shownText(text: String) = core.shownText(text)
        override fun configure(options: EngineOptions) = core.configure(options)
        override fun punctuationKeys() = core.punctuationKeys()
        override fun startPunctuationKeys() = core.startPunctuationKeys()
        override fun conf(path: String, old: String?) = modules?.conf(path, old)
        override fun close() = Unit
    }

    /**
     * [told] handles what each entry told and answers its answer. The host's door refusing (closed, reentered, its own
     * panic) is logged and answered as [Empty] answers: Kotlin's host never threw at HostApi's callers either.
     */
    class Rust(val door: RustHostDoor, private val defaultGroup: String, private val told: (HostOut) -> Boolean) : HostSeam {
        // the Rust host keeps what 清除 dropped: the app holds this stand-in for it
        private var cleared: Pair<HostCore.Retyping, org.fcitx.fcitx5.android.engine.rs.ffi.RsRetyping>? = null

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
        override fun isEmpty() = guard(true) { door.isEmpty() }
        override fun reset(drop: Boolean) {
            entry { door.enter { reset(it, drop) } }
        }
        override fun dropPredictions() = entry { door.enter { dropPredictions(it) } }
        override fun clearTyped(keyboard: (im: String) -> Any?): HostCore.Retyping? = guard(null) {
            val im = door.currentInputMethod()
            val on = keyboard(im)
            val (typing, out) = door.clearTyped(on?.toString())
            told(out)
            // keys: only whether they were kept back (null) or not (empty), never read as the keys: those stay in the Rust host
            typing?.let { HostCore.Retyping(it.im, keys = it.keys?.let { emptyList() }, keyboard = on) }
                .also { cleared = it?.let { r -> r to typing!! } }
        }
        override fun retype(typing: HostCore.Retyping, keyboard: Any?): Boolean {
            val kept = cleared?.takeIf { it.first === typing }?.second ?: return false
            return entry { door.retype(kept, keyboard?.toString()) }
        }
        override fun moveCursor(position: Int) {
            entry { door.enterPinned { moveCursor(it, position) } }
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
        override fun configure(options: EngineOptions) {
            // unpinned though a reading shown on or off decodes again: settings sent may start the engine-model thread
            entry { door.configure(options.text()) }
        }
        override fun punctuationKeys() = guard(emptyMap()) { door.punctuationKeys() }
        override fun startPunctuationKeys() = guard(emptyMap()) { door.startPunctuationKeys() }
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
        override fun isEmpty() = true
        override fun reset(drop: Boolean) = Unit
        override fun dropPredictions() = false
        override fun clearTyped(keyboard: (im: String) -> Any?): HostCore.Retyping? = null
        override fun retype(typing: HostCore.Retyping, keyboard: Any?) = false
        override fun moveCursor(position: Int) = Unit
        override fun enabled() = emptyList<String>()
        override fun setInputMethods(list: List<String>) = Unit
        override fun toggle() = Unit
        override fun setCurrentInputMethod(im: String) = Unit
        override fun switchInputMethod(im: String) = Unit
        override fun enumerate(forward: Boolean) = Unit
        override fun currentInputMethod() = ""
        override fun triggerQuickPhrase() = Unit
        override fun quickPhraseAt(index: Int): QuickPhraseBook.Found? = null
        override fun triggerUnicode() = Unit
        override fun focus(focus: Boolean) = Unit
        override fun focusOutIn() = Unit
        override fun activate(uid: Int) = Unit
        override fun deactivate(uid: Int) = Unit
        override fun setCapabilities(flags: Long) = Unit
        override fun statusArea() = emptyList<StatusEntry>()
        override fun activateAction(id: Int) = Unit
        override fun candidates(offset: Int, limit: Int) = emptyList<CandidateEntry>()
        override fun candidateActions(index: Int) = emptyList<Pair<Int, String>>()
        override fun triggerCandidateAction(index: Int, id: Int, text: String) = Unit
        override fun setCandidatePagingMode(mode: Int) = Unit
        override fun offsetCandidatePage(delta: Int) = Unit
        override fun actOnCandidate(index: Int, id: Int, text: String) = false
        override fun shownText(text: String) = text
        override fun configure(options: EngineOptions) = Unit
        override fun punctuationKeys() = emptyMap<String, String>()
        override fun startPunctuationKeys() = emptyMap<String, String>()
        override fun conf(path: String, old: String?): String? = null
        override fun close() = Unit
    }
}
