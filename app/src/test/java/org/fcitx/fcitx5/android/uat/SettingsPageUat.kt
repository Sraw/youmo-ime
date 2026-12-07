/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.Looper
import android.view.View
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.fragment.app.Fragment
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.until as waitUntil
import org.junit.After
import org.junit.Before
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowDialog
import java.time.Duration

/** The settings app on a [FakeHostApi] with the text pack in, and what its pages' tests read and tap. */
abstract class SettingsPageUat {

    // the text pack in: PackStore is the JVM's, and a run with no test before that set a shelf read an empty one
    @Before
    fun phone() {
        phoneStorage()
        TestShelves.use()
    }

    protected val api = FakeHostApi()
    protected var st = SettingsHarness(api)
    protected val activity get() = st.activity

    @After
    fun close() = st.close()

    protected fun idle() = st.idle()

    // a page's work done off the main thread: waited for, as a user would
    protected fun until(what: String, test: () -> Boolean) =
        waitUntil(what, { "; shown ${shown()}" }, step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }, done = test)

    protected fun open(route: SettingsRoute) = st.open(route)

    protected val page: Fragment get() = st.page

    protected fun s(id: Int, vararg args: Any) = st.s(id, *args)


    protected fun shown(): List<String> = KeyboardHarness.all(activity.window.decorView)
        .filter { it.isShown && it is TextView }.map { (it as TextView).text.toString() }.toList()

    protected fun view(text: String): View = KeyboardHarness.all(activity.window.decorView)
        .first { it.isShown && it is TextView && it.text.toString() == text }

    protected fun clickable(v: View): View = generateSequence(v) { it.parent as? View }.first { it.hasOnClickListeners() || it.isLongClickable }

    // a dialog opened by a tap may show a looper turn later under load
    protected fun dialog(): AlertDialog {
        until("a dialog showing") { ShadowDialog.getLatestDialog()?.isShowing == true }
        return ShadowDialog.getLatestDialog() as AlertDialog
    }
}
