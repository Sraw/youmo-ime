/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.engine.rs.HostAnswered
import org.fcitx.fcitx5.android.engine.rs.HostOut
import org.fcitx.fcitx5.android.engine.rs.HostTold
import org.fcitx.fcitx5.android.engine.rs.RustHostDoor
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostSetup
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleInputs
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.HostStrings

/**
 * The Rust host over [UatEngines]' engine, as KotlinHost drives it: [apply] is told each event once its entry returned.
 * Its timers run on [UatEngines.Clock], only in [advance].
 */
class UatHost(modules: RsModuleInputs? = null, strings: HostStrings = HostStrings.ENGLISH, private val apply: (HostEvent) -> Unit) {
    private val engines = UatEngines.unhosted()
    private val door: RustHostDoor
    private var due: Long? = null

    /** What the engine answered last, null before its first key. */
    var answered: HostAnswered? = null
        private set

    // an engine call that failed inside an entry, which the host goes on from
    private var crash: Throwable? = null

    init {
        val (opened, made) = RustHostDoor.open(engines, setup(strings), modules)
        door = opened
        UatEngines.hosted(opened)
        told(HostOut(false, made, null))
        // the status panel's 五笔 98 row
        told(door.setPlatformFacts(engines.settings.nineKeys, hasWubi98 = true))
        configured()
    }

    private var told: Pair<Int, Boolean>? = null

    // the router reads the page and English's suggestions from the options, which the engine's settings go along with
    private fun configured() {
        val settings = engines.settings
        door.setQuickPhraseHooks(('2'..'9').map { settings.nineKeys.letters(it) }, null, engines.useHabits)
        val now = settings.pageSize to settings.englishSuggest
        if (now == told) return
        told = now
        val options = EngineOptions()
        options.set(EngineSettings.PAGE_SIZE, settings.pageSize.toString())
        options.set(EngineSettings.ENGLISH_SUGGEST, if (settings.englishSuggest) "True" else "False")
        told(door.configure(options.text()))
        engines.settings = settings
    }

    private fun told(out: HostOut): Boolean {
        out.answered?.let {
            answered = it
            crash = crash ?: it.failure
        }
        due = out.nextDue
        out.told.forEach { if (it is HostTold.Event) apply(it.event) }
        return out.answer
    }

    /** The first failure of the engine since the last call, thrown. */
    fun rethrow() {
        crash?.let { crash = null; throw AssertionError("the engine threw", it) }
    }

    /** [millis] pass, the timers due in them run at their times. */
    fun advance(millis: Long) {
        val end = UatEngines.Clock.uptimeMillis() + millis
        while (true) {
            val at = due?.takeIf { it <= end } ?: break
            due = null
            UatEngines.Clock.away((at - UatEngines.Clock.uptimeMillis()).coerceAtLeast(0))
            told(door.tick())
        }
        UatEngines.Clock.away(end - UatEngines.Clock.uptimeMillis())
    }

    fun uptimeMillis(): Long = UatEngines.Clock.uptimeMillis()

    fun sendKey(sym: Int, states: Int = 0, virtual: Boolean = false, release: Boolean = false, payload: Action? = null): Boolean {
        configured()
        return told(door.sendKey(sym, states, release, virtual, 0, payload))
    }

    fun select(index: Int, text: String = "") = told(door.enterPinned { select(it, index, text) })

    fun commitFirst() = told(door.enterPinned { commitFirst(it) })

    fun reset() = told(door.enter { reset(it, false) })

    fun moveCursor(position: Int) = told(door.enterPinned { moveCursor(it, position) })

    fun setInputMethods(list: List<String>) = told(door.enter { setInputMethods(it, list) })

    fun setCurrentInputMethod(im: String) = told(door.enter { setCurrentInputMethod(it, im) })

    fun currentInputMethod(): String = door.currentInputMethod()

    fun triggerQuickPhrase(): Boolean {
        configured()
        return told(door.enter { triggerQuickPhrase(it) })
    }

    fun triggerUnicode() = told(door.enter { triggerUnicode(it) })

    fun focus(focus: Boolean) = told(door.enter { focus(it, focus) })

    fun focusOutIn() = told(door.enter { focusOutIn(it) })

    fun activate(uid: Int) = told(door.enter { activate(it, uid) })

    fun deactivate(uid: Int) = told(door.enter { deactivate(it, uid) })

    fun setCapabilities(flags: Long) = told(door.enter { setCapabilities(it, flags) })

    fun statusArea() = door.statusArea()

    fun activateAction(id: Int) = told(door.enter { activateAction(it, id) })

    fun setCandidatePagingMode(mode: Int) = told(door.enter { setCandidatePagingMode(it, mode) })

    fun offsetCandidatePage(delta: Int) = told(door.enterPinned { offsetCandidatePage(it, delta) })

    fun actOnCandidate(index: Int, id: Int, text: String) = told(door.enterPinned { actOnCandidate(it, index, id, text) })

    fun candidates(offset: Int, limit: Int) = door.candidates(offset, limit)

    fun shownText(text: String): String = door.shownText(text)

    companion object {
        internal fun setup(strings: HostStrings) = RsHostSetup(
            "", firstRun = true, showInputMethodInformation = false, autoLevel = ModelLevel.HIGH.name, strings = RustHostDoor.strings(strings),
        )
    }
}
