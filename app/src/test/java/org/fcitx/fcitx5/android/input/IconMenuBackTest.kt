/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.app.Activity
import android.content.Context
import android.view.View
import android.widget.FrameLayout
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
class IconMenuBackTest {

    /** The keyboard window's, whose callbacks the system calls on back. */
    private class Keys(ctx: Context) : FrameLayout(ctx), OnBackInvokedDispatcher {
        val taking = mutableListOf<OnBackInvokedCallback>()

        override fun findOnBackInvokedDispatcherForChild(child: View, requester: View) = this
        override fun registerOnBackInvokedCallback(priority: Int, callback: OnBackInvokedCallback) {
            taking += callback
        }

        override fun unregisterOnBackInvokedCallback(callback: OnBackInvokedCallback) {
            taking -= callback
        }
    }

    // Android 16's back put the whole keyboard away with the menu
    @Test
    @Config(sdk = [36])
    fun backClosesTheMenuAloneAndIsTheKeyboardsAgainOnceItIsGone() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val keys = Keys(activity)
        val anchor = View(activity).also(keys::addView)
        activity.setContentView(keys)
        val open = OpenMenu()
        val menu = IconMenu(anchor, listOf(IconMenu.Row("a"))) {}
        open.show(menu)
        assertTrue(open.shown!!.isShowing)
        keys.taking.single().onBackInvoked()
        assertEquals(null to 0, open.shown to keys.taking.size)
        // closed another way
        open.show(menu)
        assertEquals(1, keys.taking.size)
        open.close()
        assertEquals(0, keys.taking.size)
    }
}
