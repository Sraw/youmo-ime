/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.host.KeySyms
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.Description
import org.junit.runners.model.Statement
import java.io.File

/** contract: [EngineReplay]'s named keys are fcitx's keysyms as [KeySyms.fromString] reads them, or a case would pass here and fail on the phone. */
class EngineReplayContractTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    @Test
    fun theNamedKeysAreFcitxSKeysyms() {
        for ((key, sym) in EngineReplay.NAMED_KEYS) {
            assertEquals(key, KeySyms.fromString(key.removePrefix("FcitxKey_")), sym)
        }
    }

    @Test
    fun anErrorOfTheUsersFilesFailsTheCaseThatMadeIt() {
        val case = object : Statement() {
            override fun evaluate() {
                val engines = UatEngines.fresh()
                UatEngines.dictionaryFile = File(UatEngines.tempDir("uat-broken"), "merged.ymd").apply { writeText("no dictionary") }
                engines.reload()
            }
        }
        val failed = assertThrows(Throwable::class.java) { UserFileErrors().apply(case, Description.EMPTY).evaluate() }
        assertTrue("$failed", failed.message.orEmpty().startsWith("user files: "))
    }
}
