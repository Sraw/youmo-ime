/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.pack.BundledPackFlow.Action
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Delivery
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Problem
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Shown
import org.fcitx.fcitx5.android.pack.TestPacks.Companion.TEXT_FILES
import org.junit.Assert.assertEquals
import org.junit.Test

class BundledPackFlowTest {

    private val flow = BundledPackFlow()

    private val manifest by lazy { PackManifest.parse(TestPacks().manifest(PackKind.TEXT, TEXT_FILES, 3, 2)) }

    private fun play(status: Delivery, errorCode: Int = 0, usable: Boolean = false, foreground: Boolean = false, done: Long = 0, total: Long = 0) =
        flow.delivery(status, done, total, errorCode, usable, foreground)

    private fun refused(why: Refusal) = ImportResult.Refused(why)

    @Test
    fun `Play's codes read as its constants`() {
        assertEquals(Delivery.WAITING_FOR_WIFI, Delivery.of(7))
        assertEquals(Delivery.REQUIRES_USER_CONFIRMATION, Delivery.of(9))
        assertEquals(Delivery.UNKNOWN, Delivery.of(42))
        assertEquals(Problem.NO_SPACE, Problem.of(-10))
        assertEquals(Problem.NETWORK, Problem.of(-6))
        assertEquals(Problem.OTHER, Problem.of(-100))
    }

    @Test
    fun `at the start Play's copy is imported, else the pack fetched while none is usable`() {
        assertEquals(Action.IMPORT, BundledPackFlow().started(usable = false, downloaded = true))
        assertEquals(Action.FETCH, BundledPackFlow().started(usable = false, downloaded = false))
        assertEquals(Action.NOTHING, BundledPackFlow().started(usable = true, downloaded = false))
    }

    @Test
    fun `a fetch answered with waiting for Wi-Fi shows it and asks once, on the app's activity`() {
        flow.started(usable = false, downloaded = false)
        assertEquals(Action.NOTHING, play(Delivery.WAITING_FOR_WIFI))
        assertEquals(Shown.WaitingForWifi, flow.shown)
        assertEquals(Action.CONFIRM, flow.resumed(usable = false, fromGate = false))
        // Play's dialog closing resumes the activity again
        assertEquals(Action.NOTHING, flow.resumed(usable = false, fromGate = false))
        assertEquals(Action.NOTHING, play(Delivery.WAITING_FOR_WIFI, foreground = true))
    }

    @Test
    fun `asked straight away when the wait comes while the app is in front`() {
        flow.started(usable = false, downloaded = false)
        assertEquals(Action.CONFIRM, play(Delivery.WAITING_FOR_WIFI, foreground = true))
    }

    @Test
    fun `a no is kept till the user taps the gate`() {
        flow.started(usable = false, downloaded = false)
        play(Delivery.WAITING_FOR_WIFI)
        assertEquals(Action.CONFIRM, flow.resumed(usable = false, fromGate = false))
        flow.confirmed(accepted = false)
        play(Delivery.PENDING)
        play(Delivery.WAITING_FOR_WIFI)
        assertEquals(Action.NOTHING, flow.resumed(usable = false, fromGate = false))
        assertEquals(Action.CONFIRM, flow.resumed(usable = false, fromGate = true))
    }

    @Test
    fun `a new wait after a download started is asked about again`() {
        flow.started(usable = false, downloaded = false)
        play(Delivery.WAITING_FOR_WIFI)
        assertEquals(Action.CONFIRM, flow.resumed(usable = false, fromGate = false))
        flow.confirmed(accepted = true)
        play(Delivery.DOWNLOADING, done = 1, total = 10)
        assertEquals(Action.CONFIRM, play(Delivery.WAITING_FOR_WIFI, foreground = true))
    }

    @Test
    fun `nothing is asked once the keyboard types`() {
        flow.started(usable = true, downloaded = false)
        assertEquals(Action.NOTHING, play(Delivery.WAITING_FOR_WIFI, usable = true, foreground = true))
        assertEquals(Action.NOTHING, flow.resumed(usable = true, fromGate = true))
    }

    @Test
    fun `Play wanting its confirmation is shown as such and asked`() {
        flow.started(usable = false, downloaded = false)
        assertEquals(Action.CONFIRM, play(Delivery.REQUIRES_USER_CONFIRMATION, foreground = true))
        assertEquals(Shown.NeedsConfirmation, flow.shown)
    }

    @Test
    fun `the download's percent and size are kept, the percent told only to who came from the gate`() {
        flow.started(usable = false, downloaded = false)
        play(Delivery.DOWNLOADING, done = 165, total = 330)
        assertEquals(Shown.Downloading(50), flow.shown)
        assertEquals(330L, flow.size)
        assertEquals(Action.NOTHING, flow.resumed(usable = false, fromGate = false))
        assertEquals(Action.SHOW_PROGRESS, flow.resumed(usable = false, fromGate = true))
    }

    @Test
    fun `a failed download says why and is tried again when the app opens, one try at a time`() {
        flow.started(usable = false, downloaded = false)
        play(Delivery.FAILED, errorCode = -6)
        assertEquals(Shown.Failed(Problem.NETWORK), flow.shown)
        assertEquals(Action.RETRY, flow.resumed(usable = false, fromGate = false))
        assertEquals(Action.NOTHING, flow.resumed(usable = false, fromGate = false))
        flow.fetchFailed(-10)
        assertEquals(Shown.Failed(Problem.NO_SPACE), flow.shown)
        assertEquals(Action.RETRY, flow.resumed(usable = false, fromGate = false))
    }

    @Test
    fun `nothing is done before the start`() {
        assertEquals(Action.NOTHING, flow.resumed(usable = false, fromGate = true))
    }

    @Test
    fun `a completed download is imported, then Play's copy removed`() {
        flow.started(usable = false, downloaded = false)
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED))
        assertEquals(Shown.Installing, flow.shown)
        assertEquals(Action.REMOVE, flow.imported(ImportResult.Imported(manifest, null), usable = true))
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(Action.REMOVE, flow.imported(null, usable = true))
    }

    @Test
    fun `a completed report with no copy left leaves the installing state, and the app opening tries again`() {
        flow.started(usable = false, downloaded = false)
        play(Delivery.COMPLETED)
        flow.missing()
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(Action.RETRY, flow.resumed(usable = false, fromGate = false))
    }

    @Test
    fun `no space for the import keeps Play's copy and tries the import again when the app opens`() {
        flow.started(usable = false, downloaded = true)
        assertEquals(Action.NOTHING, flow.imported(refused(Refusal.NoSpace(315, 10)), usable = false))
        assertEquals(Shown.Failed(Problem.NO_SPACE), flow.shown)
        assertEquals(Action.RETRY, flow.resumed(usable = false, fromGate = false))
    }

    @Test
    fun `any other refusal drops Play's copy and downloads it again when the app opens, once, then says it is broken`() {
        val refusals = listOf(
            Refusal.NotAPack("no manifest.json"),
            Refusal.BadSignature("0123456789abcdef"),
            Refusal.BadFile("engine/pinyin.data"),
            Refusal.Incompatible(manifest, PackRequirement.of(PackKind.TEXT, 4, 4)),
            Refusal.Unsupported(manifest, Refusal.Unsupported.Reason.CPU),
            Refusal.Unreadable("I/O error"),
        )
        for (why in refusals) {
            val flow = BundledPackFlow()
            flow.started(usable = false, downloaded = true)
            assertEquals(why.javaClass.simpleName, Action.REMOVE, flow.imported(refused(why), usable = false))
            assertEquals(Shown.Failed(Problem.DAMAGED), flow.shown)
            assertEquals(Action.REFETCH, flow.resumed(usable = false, fromGate = false))
            assertEquals(Action.NOTHING, flow.resumed(usable = false, fromGate = false))
            flow.delivery(Delivery.COMPLETED, 0, 0, 0, usable = false, foreground = false)
            assertEquals(why.javaClass.simpleName, Action.REMOVE, flow.imported(refused(why), usable = false))
            assertEquals(Shown.Failed(Problem.BROKEN), flow.shown)
            assertEquals(Action.NOTHING, flow.resumed(usable = false, fromGate = true))
        }
    }

    @Test
    fun `a copy with no pack in it counts as broken while the keyboard cannot type`() {
        flow.started(usable = false, downloaded = true)
        assertEquals(Action.REMOVE, flow.imported(null, usable = false))
        assertEquals(Shown.Failed(Problem.DAMAGED), flow.shown)
    }

    @Test
    fun `a refused update of a usable pack is dropped without a download`() {
        flow.started(usable = true, downloaded = true)
        assertEquals(Action.REMOVE, flow.imported(refused(Refusal.BadFile("engine/pinyin.data")), usable = true))
        assertEquals(Shown.Idle, flow.shown)
    }

    @Test
    fun `a second completed report while the import runs starts no second import`() {
        flow.started(usable = false, downloaded = true)
        assertEquals(Action.NOTHING, play(Delivery.COMPLETED))
        flow.imported(ImportResult.Imported(manifest, null), usable = true)
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED))
    }

    @Test
    fun `a fetch Play takes nothing on fails, and the app opening tries again`() {
        flow.started(usable = false, downloaded = false)
        play(Delivery.NOT_INSTALLED)
        assertEquals(Shown.Failed(Problem.OTHER), flow.shown)
        assertEquals(Action.RETRY, flow.resumed(usable = false, fromGate = false))
    }

    @Test
    fun `Play's own not installed report after a removal changes nothing`() {
        flow.started(usable = false, downloaded = true)
        flow.imported(ImportResult.Imported(manifest, null), usable = true)
        play(Delivery.NOT_INSTALLED, usable = true)
        assertEquals(Shown.Idle, flow.shown)
    }

    @Test
    fun `a no to Play's own confirmation is kept too`() {
        flow.started(usable = false, downloaded = false)
        assertEquals(Action.CONFIRM, play(Delivery.REQUIRES_USER_CONFIRMATION, foreground = true))
        flow.confirmed(accepted = false)
        assertEquals(Action.NOTHING, flow.resumed(usable = false, fromGate = false))
        assertEquals(Action.CONFIRM, flow.resumed(usable = false, fromGate = true))
    }

    @Test
    fun `a dialog with no activity left to show on is asked at the next resume`() {
        flow.started(usable = false, downloaded = false)
        assertEquals(Action.CONFIRM, play(Delivery.WAITING_FOR_WIFI, foreground = true))
        flow.notAsked()
        assertEquals(Action.CONFIRM, flow.resumed(usable = false, fromGate = false))
    }

    @Test
    fun `no space with a usable pack keeps Play's copy for the next start, nothing asked`() {
        flow.started(usable = true, downloaded = true)
        assertEquals(Action.NOTHING, flow.imported(refused(Refusal.NoSpace(315, 10)), usable = true))
        assertEquals(Action.NOTHING, flow.resumed(usable = true, fromGate = false))
    }
}
