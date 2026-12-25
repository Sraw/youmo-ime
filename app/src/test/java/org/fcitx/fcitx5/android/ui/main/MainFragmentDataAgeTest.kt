/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import io.mockk.every
import io.mockk.mockkObject
import io.mockk.unmockkObject
import io.mockk.verify
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustDataAge
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The home page's card on old data, and the page where the engine library cannot say. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class MainFragmentDataAgeTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @Before
    fun mock() = mockkObject(RustDataAge)

    @After
    fun close() {
        st.close()
        unmockkObject(RustDataAge)
    }

    // the first row of the page
    private fun first(): String {
        st.activity
        st.idle()
        return st.pref(R.string.input_methods).parent!!.getPreference(0).title.toString()
    }

    @Test
    fun oldDataHasItsCardFirst() {
        every { RustDataAge.isStale(any(), any(), any()) } returns true
        assertEquals(st.s(R.string.data_outdated), first())
    }

    @Test
    fun theSettingsOpenWhereTheEngineLibraryDoesNotLoad() {
        every { RustDataAge.isStale(any(), any(), any()) } throws UnsatisfiedLinkError("no libyoumo_engine_ffi.so")
        assertEquals(st.s(R.string.input_methods), first())
        verify { RustDataAge.isStale(any(), any(), any()) }
    }
}
