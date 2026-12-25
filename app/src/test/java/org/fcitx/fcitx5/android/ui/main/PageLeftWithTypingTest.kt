/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.content.Intent
import android.widget.EditText
import androidx.appcompat.app.AlertDialog
import com.google.android.material.floatingactionbutton.FloatingActionButton
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.ui.main.settings.AddressSuffixesFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog

/** The keyboard's ⋯ opens another page while a dialog of the one shown holds what the user typed. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PageLeftWithTypingTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @After
    fun close() = st.close()

    private fun latest() = ShadowDialog.getLatestDialog() as AlertDialog

    private fun adding(typed: String): AlertDialog {
        st.open(SettingsRoute.AddressSuffixes(AddressSuffixesFragment.EMAIL))
        KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<FloatingActionButton>().single().performClick()
        st.idle()
        return latest().also { d -> KeyboardHarness.all(d.window!!.decorView).filterIsInstance<EditText>().single().setText(typed) }
    }

    private fun toKeys() = st.newIntent(Intent(Intent.ACTION_RUN).putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.Keys))

    private val on get() = st.page is AddressSuffixesFragment

    @Test
    @Uat("ST-653")
    fun whatIsTypedIsAskedAboutFirst() {
        val typing = adding("work.cn")
        toKeys()
        val asked = latest()
        assertTrue("asked", asked !== typing && asked.isShowing && typing.isShowing && on)
        asked.getButton(AlertDialog.BUTTON_NEGATIVE).performClick()
        st.idle()
        assertTrue("kept", on && typing.isShowing)
        toKeys()
        latest().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        st.idle()
        assertFalse("dropped", on)
        assertFalse("over the next page", typing.isShowing)
    }

    @Test
    fun withNothingTypedThePageOpensAtOnce() {
        val empty = adding("")
        toKeys()
        assertFalse(on)
        assertFalse(empty.isShowing)
    }

    // a dialog left over the next page crashed as it was answered
    @Test
    fun aPagesQuestionGoesWithIt() {
        prefs.set(AppPrefs.getInstance().internal.rememberedAddresses, "2\tzhang@qq.com")
        st.open(SettingsRoute.Addresses)
        st.pref(R.string.forget_all_addresses).performClick()
        st.idle()
        val asked = latest()
        assertTrue(asked.isShowing)
        toKeys()
        assertFalse(asked.isShowing)
    }
}
