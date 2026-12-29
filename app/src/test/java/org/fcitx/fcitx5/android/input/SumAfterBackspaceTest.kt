/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.os.Looper
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class SumAfterBackspaceTest {

    private class Field : SumAfterBackspace.Field {
        override var told = true
        override var settled = true
        override var selecting = false
        var offered = 0
        override fun offer() {
            offered++
        }
    }

    private val field = Field()
    private val scope = CoroutineScope(Dispatchers.Main.immediate)
    private val sum = SumAfterBackspace(field, scope)

    @After
    fun over() = scope.cancel()

    private fun waitFor(ms: Long) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    private fun offered(times: Int) = assertEquals(times, field.offered)

    @Test
    fun oneIsOfferedAtItsReport() {
        waitFor(1000)
        sum.reported(alone = true)
        offered(0)
        sum.backspace(deletes = true)
        offered(0)
        sum.reported(alone = true)
        offered(1)
        sum.reported(alone = true)
        offered(1)
    }

    @Test
    fun nothingDeletedOffersNothing() {
        waitFor(1000)
        sum.backspace(deletes = false)
        sum.reported(alone = true)
        offered(0)
    }

    @Test
    fun aHeldOneIsOfferedOnceAfterTheLast() {
        waitFor(1000)
        sum.backspace(deletes = true)
        sum.reported(alone = true)
        offered(1)
        repeat(5) {
            waitFor(50)
            sum.backspace(deletes = true)
            sum.reported(alone = true)
        }
        offered(1)
        waitFor(199)
        offered(1)
        waitFor(2)
        offered(2)
    }

    @Test
    fun aHeldOneIsNotOfferedOverASelectionOrAnotherPlace() {
        for (change in listOf<Field.() -> Unit>({ selecting = true }, { told = false })) {
            waitFor(1000)
            field.selecting = false
            field.told = true
            sum.backspace(deletes = true)
            waitFor(50)
            sum.backspace(deletes = true)
            sum.reported(alone = true)
            field.change()
            waitFor(300)
            offered(0)
        }
    }

    // the place told may be one passed on the way: the one it settles at is read again
    @Test
    fun aReportOnTheWayIsReadAgainWhereItSettles() {
        waitFor(1000)
        sum.backspace(deletes = true)
        field.told = false
        sum.reported(alone = true)
        offered(0)
        field.told = true
        field.settled = false
        sum.reported(alone = true)
        field.settled = true
        sum.reported(alone = true)
        offered(2)
        sum.reported(alone = true)
        offered(2)
    }

    @Test
    fun forgottenItIsNotOffered() {
        waitFor(1000)
        sum.backspace(deletes = true)
        waitFor(50)
        sum.backspace(deletes = true)
        sum.reported(alone = true)
        sum.forget()
        waitFor(300)
        sum.reported(alone = true)
        offered(0)
        // and the next is a single one again
        sum.backspace(deletes = true)
        sum.reported(alone = true)
        offered(1)
    }
}
