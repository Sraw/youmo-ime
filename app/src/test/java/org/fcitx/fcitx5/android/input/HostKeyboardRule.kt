/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import java.io.File
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.core.keyboardOn
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.rules.ExternalResource
import org.fcitx.fcitx5.android.until as waitUntil

/** A real [KotlinHost] on a fresh home with a [KeyboardHarness]; inside a PrefsRule use `order = 1`, so the keyboard closes before settings are set back. */
class HostKeyboardRule(private val dir: String, private val after: () -> Unit = {}) : ExternalResource() {

    private lateinit var home: File
    lateinit var fcitx: KotlinHost
        private set
    lateinit var h: KeyboardHarness
        private set

    private var started = false

    /** The keyboard is not started. One already up is taken down first. */
    fun up(side: (File) -> KotlinHost.EngineSide = { TinyEngine(it) }, api: (KotlinHost) -> HostApi = { it }): KeyboardHarness {
        down()
        started = true
        home = File(appContext.filesDir, dir).apply { deleteRecursively() }
        fcitx = startedHost(side(home))
        h = keyboardOn(fcitx, api(fcitx))
        return h
    }

    /** The keyboard's process anew on the same home, as after a restart; not started. */
    fun reopened(): KeyboardHarness {
        h.close()
        fcitx.stop()
        fcitx = startedHost(TinyEngine(home), firstRun = false)
        h = keyboardOn(fcitx, fcitx)
        return h
    }

    /** The letters typed, without the spaces between syllables. */
    val preedit get() = fcitx.inputPanelCached.preedit.toString().replace(" ", "")

    /** The host answers on its thread, the keyboard draws on main: runs both till [done]. */
    fun until(what: String, state: () -> Any? = { "field [${h.field.text}] preedit [$preedit]" }, done: () -> Boolean) =
        waitUntil(what, state, step = { h.idle() }, done = done)

    fun synced() = h.hostSynced()

    /** Run after the test, and before another host. */
    fun down() {
        if (!started) return
        started = false
        if (::h.isInitialized) h.close()
        if (::fcitx.isInitialized) fcitx.stop()
        home.deleteRecursively()
    }

    override fun after() {
        down()
        after.invoke()
    }
}

/** With a real host: what was asked of it before is done, and told to the keyboard. */
fun KeyboardHarness.hostSynced() {
    var done = false
    service.postFcitxJob { done = true }
    waitUntil("the host's queue done", step = { idle() }) { done }
    idle()
}

/**
 * With a real host, a candidate tapped. Only of the list the keys before made: the one still drawn while the host is at a
 * key may have [text] too, at another place, and the host refuses that tap.
 */
fun KeyboardHarness.pick(text: String) {
    hostSynced()
    relayout()
    tap(entry(text) ?: error("no $text to pick in ${texts(inputView)}"))
}
