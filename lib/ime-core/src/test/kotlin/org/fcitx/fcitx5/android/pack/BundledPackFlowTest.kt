/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.pack.BundledPackFlow.Action
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Delivery
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Memory
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Problem
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Shown
import org.fcitx.fcitx5.android.pack.TestPacks.Companion.TEXT_FILES
import org.junit.Assert.assertEquals
import org.junit.Test

class BundledPackFlowTest {

    private val flow = BundledPackFlow()

    private val manifest by lazy { PackManifest.parse(TestPacks().manifest(PackKind.TEXT, TEXT_FILES, 3, 2)) }

    private fun play(
        status: Delivery,
        errorCode: Int = 0,
        usable: Boolean = false,
        foreground: Boolean = false,
        done: Long = 0,
        total: Long = 0,
        answer: Boolean = false,
    ) = flow.delivery(status, done, total, errorCode, usable, foreground, answer)

    private fun start(usable: Boolean = false, downloaded: Boolean = false, memory: Memory = Memory()) = flow.started(usable, downloaded, memory)

    private fun resume(usable: Boolean = false, downloaded: Boolean = false, fromGate: Boolean = false) = flow.resumed(usable, downloaded, fromGate)

    private fun refused(why: Refusal) = ImportResult.Refused(why)

    private val damaged = refused(Refusal.BadFile("engine/pinyin.data"))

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
        assertEquals(Action.IMPORT, BundledPackFlow().started(usable = false, downloaded = true, memory = Memory()))
        assertEquals(Action.FETCH, BundledPackFlow().started(usable = false, downloaded = false, memory = Memory()))
        assertEquals(Action.NOTHING, BundledPackFlow().started(usable = true, downloaded = false, memory = Memory()))
    }

    @Test
    fun `a fetch answered with waiting for Wi-Fi shows it and asks once, on the app's activity`() {
        start()
        assertEquals(Action.NOTHING, play(Delivery.WAITING_FOR_WIFI, answer = true))
        assertEquals(Shown.WaitingForWifi, flow.shown)
        assertEquals(Action.CONFIRM, resume())
        // Play's dialog closing resumes the activity again
        assertEquals(Action.NOTHING, resume())
        assertEquals(Action.NOTHING, play(Delivery.WAITING_FOR_WIFI, foreground = true))
    }

    @Test
    fun `asked straight away when the wait comes while the app is in front`() {
        start()
        assertEquals(Action.CONFIRM, play(Delivery.WAITING_FOR_WIFI, foreground = true))
    }

    @Test
    fun `a no is kept till the user taps the gate`() {
        start()
        play(Delivery.WAITING_FOR_WIFI)
        assertEquals(Action.CONFIRM, resume())
        flow.confirmed(accepted = false)
        play(Delivery.PENDING)
        play(Delivery.WAITING_FOR_WIFI)
        assertEquals(Action.NOTHING, resume())
        assertEquals(Action.CONFIRM, resume(fromGate = true))
    }

    @Test
    fun `a no to Play's own confirmation is kept too`() {
        start()
        assertEquals(Action.CONFIRM, play(Delivery.REQUIRES_USER_CONFIRMATION, foreground = true))
        assertEquals(Shown.NeedsConfirmation, flow.shown)
        flow.confirmed(accepted = false)
        assertEquals(Action.NOTHING, resume())
        assertEquals(Action.CONFIRM, resume(fromGate = true))
    }

    @Test
    fun `a new wait after a download started is asked about again`() {
        start()
        play(Delivery.WAITING_FOR_WIFI)
        assertEquals(Action.CONFIRM, resume())
        flow.confirmed(accepted = true)
        play(Delivery.DOWNLOADING, done = 1, total = 10)
        assertEquals(Action.CONFIRM, play(Delivery.WAITING_FOR_WIFI, foreground = true))
    }

    @Test
    fun `a dialog not shown is asked at the next resume`() {
        start()
        assertEquals(Action.CONFIRM, play(Delivery.WAITING_FOR_WIFI, foreground = true))
        flow.notAsked()
        assertEquals(Action.CONFIRM, resume())
    }

    @Test
    fun `nothing is asked once the keyboard types`() {
        start(usable = true)
        assertEquals(Action.NOTHING, play(Delivery.WAITING_FOR_WIFI, usable = true, foreground = true))
        assertEquals(Action.NOTHING, resume(usable = true, fromGate = true))
    }

    @Test
    fun `the download's percent and size are kept, the percent told only to who came from the gate`() {
        start()
        play(Delivery.DOWNLOADING, done = 165, total = 330)
        assertEquals(Shown.Downloading(50), flow.shown)
        assertEquals(330L, flow.size)
        assertEquals(Action.NOTHING, resume())
        assertEquals(Action.SHOW_PROGRESS, resume(fromGate = true))
        flow.sized(0)
        assertEquals(330L, flow.size)
    }

    @Test
    fun `a failed download says why and is fetched again, its size told, when the app opens, one at a time`() {
        start()
        play(Delivery.FAILED, errorCode = -6)
        assertEquals(Shown.Failed(Problem.NETWORK), flow.shown)
        assertEquals(Action.FETCH_TOLD, resume())
        assertEquals(Action.NOTHING, resume())
        flow.fetchFailed(-10)
        assertEquals(Shown.Failed(Problem.NO_SPACE), flow.shown)
        assertEquals(Action.FETCH_TOLD, resume())
    }

    @Test
    fun `nothing is done before the start`() {
        assertEquals(Action.NOTHING, resume(fromGate = true))
    }

    @Test
    fun `a completed download is imported, then Play's copy removed`() {
        start()
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED))
        assertEquals(Shown.Installing, flow.shown)
        assertEquals(Action.REMOVE, flow.imported(ImportResult.Imported(manifest, null), usable = true))
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(Action.REMOVE, flow.imported(null, usable = true))
    }

    @Test
    fun `a second completed report while the import runs starts no second import`() {
        start(downloaded = true)
        assertEquals(Action.NOTHING, play(Delivery.COMPLETED, answer = true))
        flow.imported(ImportResult.Imported(manifest, null), usable = true)
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED))
    }

    @Test
    fun `a completed report with no copy left leaves the installing state, and the app opening fetches`() {
        start()
        play(Delivery.COMPLETED)
        flow.missing()
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(Action.FETCH_TOLD, resume())
    }

    @Test
    fun `a fetch Play takes nothing on fails, and the app opening tries again`() {
        start()
        play(Delivery.NOT_INSTALLED, answer = true)
        assertEquals(Shown.Failed(Problem.OTHER), flow.shown)
        assertEquals(Action.FETCH_TOLD, resume())
    }

    @Test
    fun `the listener's not installed changes nothing`() {
        start()
        assertEquals(Action.NOTHING, play(Delivery.NOT_INSTALLED))
        assertEquals(Shown.Downloading(null), flow.shown)
    }

    @Test
    fun `no space for the import keeps Play's copy and imports again when the app opens, while no completed report adds one`() {
        start(downloaded = true)
        assertEquals(Action.NOTHING, flow.imported(refused(Refusal.NoSpace(315, 10)), usable = false))
        assertEquals(Shown.Failed(Problem.NO_SPACE), flow.shown)
        assertEquals(Action.IMPORT, resume(downloaded = true))
        assertEquals(Action.NOTHING, play(Delivery.COMPLETED))
    }

    @Test
    fun `no space with a usable pack keeps Play's copy for the next start, nothing asked`() {
        start(usable = true, downloaded = true)
        assertEquals(Action.NOTHING, flow.imported(refused(Refusal.NoSpace(315, 10)), usable = true))
        assertEquals(Action.NOTHING, resume(usable = true, downloaded = true))
    }

    @Test
    fun `any other refusal drops Play's copy and waits for the user, who may download it once more, then it is broken`() {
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
            val name = why.javaClass.simpleName
            flow.started(usable = false, downloaded = true, memory = Memory())
            assertEquals(name, Action.REMOVE, flow.imported(refused(why), usable = false))
            assertEquals(name, Shown.Failed(Problem.DAMAGED), flow.shown)
            assertEquals(name, 1, flow.memory.refusals)
            assertEquals(name, Action.REFETCH, flow.resumed(usable = false, downloaded = false, fromGate = false))
            assertEquals(name, Action.NOTHING, flow.resumed(usable = false, downloaded = false, fromGate = false))
            flow.removed()
            flow.delivery(Delivery.COMPLETED, 0, 0, 0, usable = false, foreground = false, answer = false)
            assertEquals(name, Action.REMOVE, flow.imported(refused(why), usable = false))
            assertEquals(name, Shown.Failed(Problem.BROKEN), flow.shown)
            assertEquals(name, 2, flow.memory.refusals)
            assertEquals(name, Action.NOTHING, flow.resumed(usable = false, downloaded = false, fromGate = true))
        }
    }

    @Test
    fun `the removal's not installed during a refetch is no failure, and no second refetch starts`() {
        start(downloaded = true)
        flow.imported(damaged, usable = false)
        assertEquals(Action.REFETCH, resume())
        assertEquals(Action.NOTHING, play(Delivery.NOT_INSTALLED))
        assertEquals(Shown.Failed(Problem.DAMAGED), flow.shown)
        assertEquals(Action.NOTHING, resume())
        flow.removed()
        play(Delivery.PENDING, answer = true)
        assertEquals(Shown.Downloading(null), flow.shown)
        // one report per removal: another is Play giving up the new download
        assertEquals(Action.NOTHING, play(Delivery.NOT_INSTALLED))
        assertEquals(Shown.Failed(Problem.OTHER), flow.shown)
    }

    @Test
    fun `the removal's not installed may come after the new fetch's answer`() {
        start(downloaded = true)
        flow.imported(damaged, usable = false)
        assertEquals(Action.REFETCH, resume())
        flow.removed()
        play(Delivery.PENDING, answer = true)
        assertEquals(Action.NOTHING, play(Delivery.NOT_INSTALLED))
        assertEquals(Shown.Downloading(null), flow.shown)
        play(Delivery.DOWNLOADING, done = 1, total = 4)
        play(Delivery.NOT_INSTALLED)
        assertEquals(Shown.Failed(Problem.OTHER), flow.shown)
    }

    @Test
    fun `a download Play gives up after pending ends as a failure the user may retry`() {
        assertEquals(Action.FETCH, start())
        play(Delivery.PENDING, answer = true)
        assertEquals(Action.NOTHING, play(Delivery.NOT_INSTALLED))
        assertEquals(Shown.Failed(Problem.OTHER), flow.shown)
        assertEquals(Action.FETCH_TOLD, resume())
    }

    @Test
    fun `a pack imported once and gone bad since is downloaded only when the user comes back, told its size`() {
        assertEquals(Action.IMPORT, start(downloaded = true))
        flow.imported(ImportResult.Imported(manifest, null), usable = true)
        assertEquals(Memory(fetched = true, refusals = 0), flow.memory)
        // a later process: verification judged the pack damaged, Play's copy is gone
        val next = BundledPackFlow()
        assertEquals(Action.NOTHING, next.started(usable = false, downloaded = false, memory = flow.memory))
        assertEquals(Shown.Failed(Problem.OTHER), next.shown)
        assertEquals(Action.FETCH_TOLD, next.resumed(usable = false, downloaded = false, fromGate = false))
    }

    @Test
    fun `the first download is remembered once Play delivers it`() {
        assertEquals(Action.FETCH, start())
        assertEquals(Memory(), flow.memory)
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED, answer = true))
        assertEquals(Memory(fetched = true, refusals = 0), flow.memory)
    }

    @Test
    fun `the memory kept is this version's only`() {
        assertEquals(Memory(fetched = true, refusals = 2), Memory.of(6152, 6152, fetched = true, refusals = 2))
        assertEquals(Memory(), Memory.of(6142, 6152, fetched = true, refusals = 2))
        assertEquals(Memory(), Memory.of(0, 6152, fetched = false, refusals = 0))
        assertEquals(Memory(fetched = true, refusals = 0), Memory.of(6152, 6152, fetched = true, refusals = -1))
    }

    @Test
    fun `a refusal kept from an earlier process downloads nothing by itself, and one more offers nothing`() {
        assertEquals(Action.NOTHING, start(memory = Memory(fetched = true, refusals = 1)))
        assertEquals(Shown.Failed(Problem.DAMAGED), flow.shown)
        assertEquals(Action.REFETCH, resume())
        val again = BundledPackFlow()
        assertEquals(Action.NOTHING, again.started(usable = false, downloaded = false, memory = Memory(fetched = true, refusals = 2)))
        assertEquals(Shown.Failed(Problem.BROKEN), again.shown)
        assertEquals(Action.NOTHING, again.resumed(usable = false, downloaded = false, fromGate = true))
    }

    @Test
    fun `a copy imported in the end forgets the refusals`() {
        start(downloaded = true, memory = Memory(fetched = true, refusals = 1))
        flow.imported(ImportResult.Imported(manifest, null), usable = true)
        assertEquals(0, flow.memory.refusals)
    }

    @Test
    fun `a copy with no pack in it counts as a refusal while the keyboard cannot type`() {
        start(downloaded = true)
        assertEquals(Action.REMOVE, flow.imported(null, usable = false))
        assertEquals(Shown.Failed(Problem.DAMAGED), flow.shown)
    }

    @Test
    fun `a refused update of a usable pack is dropped, nothing counted`() {
        start(usable = true, downloaded = true)
        assertEquals(Action.REMOVE, flow.imported(damaged, usable = true))
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(0, flow.memory.refusals)
    }
}
