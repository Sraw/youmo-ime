/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.engine.runtime.EngineUnavailableException
import org.fcitx.fcitx5.android.until as waitUntil
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.util.concurrent.atomic.AtomicBoolean

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class PostFcitxJobTest {

    // the host's scope has no handler: a door with no engine behind it (a voice confirmation) ended the process
    @Test
    fun aJobThatThrowsIsLoggedNotCrashing() {
        // under Robolectric an uncaught throw is only printed: caught here, else the test passes without the catch
        val main = Thread.currentThread()
        val handlerWas = main.uncaughtExceptionHandler
        val thrown = ArrayList<Throwable>()
        main.uncaughtExceptionHandler = Thread.UncaughtExceptionHandler { _, e -> thrown += e }
        try {
            KeyboardHarness().use { h ->
                h.start()
                h.service.postFcitxJob { throw EngineUnavailableException(UnsatisfiedLinkError("no libyoumo_engine_ffi.so")) }
                val next = AtomicBoolean()
                h.service.postFcitxJob { next.set(true) }
                waitUntil("the job after it ran", step = { h.idle() }) { next.get() }
            }
            assertEquals(emptyList<Throwable>(), thrown)
        } finally {
            main.uncaughtExceptionHandler = handlerWas
        }
    }
}
