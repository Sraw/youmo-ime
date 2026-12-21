/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.pack.BundledPack.Standing
import org.fcitx.fcitx5.android.pack.BundledPack.Standing.CURRENT
import org.fcitx.fcitx5.android.pack.BundledPack.Standing.NONE
import org.fcitx.fcitx5.android.pack.BundledPack.Standing.OLDER
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Action
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Came
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Delivery
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Memory
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Problem
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Shown
import org.junit.Assert.assertEquals
import org.junit.Test

class BundledPackFlowTest {

    private val flow = BundledPackFlow()

    private val manifest = PackManifest(PackKind.TEXT, 3, 2, emptyList())

    private fun play(
        status: Delivery,
        errorCode: Int = 0,
        pack: Standing = NONE,
        foreground: Boolean = false,
        done: Long = 0,
        total: Long = 0,
        answer: Boolean = false,
    ) = flow.delivery(status, done, total, errorCode, pack, foreground, answer)

    private fun start(pack: Standing = NONE, downloaded: Boolean = false, memory: Memory = Memory()) = flow.started(pack, downloaded, memory)

    // the tap there is with [pack]: the gate's with none, else the 资源包 page's row
    private fun resume(pack: Standing = NONE, downloaded: Boolean = false, tapped: Boolean = false) =
        flow.resumed(pack, downloaded, if (!tapped) Came.OPENED else if (pack == NONE) Came.GATE else Came.ROW)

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
        assertEquals(Action.IMPORT, BundledPackFlow().started(pack = NONE, downloaded = true, memory = Memory()))
        assertEquals(Action.FETCH, BundledPackFlow().started(pack = NONE, downloaded = false, memory = Memory()))
        assertEquals(Action.NOTHING, BundledPackFlow().started(pack = CURRENT, downloaded = false, memory = Memory()))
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
        assertEquals(Action.CONFIRM, resume(tapped = true))
    }

    @Test
    fun `a no to Play's own confirmation is kept too`() {
        start()
        assertEquals(Action.CONFIRM, play(Delivery.REQUIRES_USER_CONFIRMATION, foreground = true))
        assertEquals(Shown.NeedsConfirmation, flow.shown)
        flow.confirmed(accepted = false)
        assertEquals(Action.NOTHING, resume())
        assertEquals(Action.CONFIRM, resume(tapped = true))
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
        start(pack = CURRENT)
        assertEquals(Action.NOTHING, play(Delivery.WAITING_FOR_WIFI, pack = CURRENT, foreground = true))
        assertEquals(Action.NOTHING, resume(pack = CURRENT, tapped = true))
    }

    @Test
    fun `the download's percent and size are kept, the percent told only to who came from the gate`() {
        start()
        play(Delivery.DOWNLOADING, done = 165, total = 330)
        assertEquals(Shown.Downloading(50), flow.shown)
        assertEquals(330L, flow.size)
        assertEquals(Action.NOTHING, resume())
        assertEquals(Action.SHOW_PROGRESS, resume(tapped = true))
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
        assertEquals(Action.NOTHING, resume(tapped = true))
    }

    @Test
    fun `a completed download is imported, then Play's copy removed`() {
        start()
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED))
        assertEquals(Shown.Installing, flow.shown)
        assertEquals(Action.REMOVE, flow.imported(ImportResult.Imported(manifest, null), pack = CURRENT))
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(Action.REMOVE, flow.imported(null, pack = CURRENT))
    }

    @Test
    fun `a second completed report while the import runs starts no second import`() {
        start(downloaded = true)
        assertEquals(Action.NOTHING, play(Delivery.COMPLETED, answer = true))
        flow.imported(ImportResult.Imported(manifest, null), pack = CURRENT)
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
        assertEquals(Action.NOTHING, flow.imported(refused(Refusal.NoSpace(315, 10)), pack = NONE))
        assertEquals(Shown.Failed(Problem.NO_SPACE), flow.shown)
        assertEquals(Action.IMPORT, resume(downloaded = true))
        assertEquals(Action.NOTHING, play(Delivery.COMPLETED))
    }

    @Test
    fun `any other refusal drops Play's copy and waits for the user, who may download it once more, then it is broken`() {
        val refusals = listOf(
            Refusal.NotAPack("no manifest.json"),
            Refusal.BadSignature("0123456789abcdef"),
            Refusal.BadFile("engine/pinyin.data"),
            Refusal.Incompatible(manifest, packRequirement(PackKind.TEXT, 4, 4)),
            Refusal.Unsupported(manifest, Refusal.Unsupported.Reason.CPU),
            Refusal.Unreadable("I/O error"),
        )
        for (why in refusals) {
            val flow = BundledPackFlow()
            val name = why.javaClass.simpleName
            flow.started(pack = NONE, downloaded = true, memory = Memory())
            assertEquals(name, Action.REMOVE, flow.imported(refused(why), pack = NONE))
            assertEquals(name, Shown.Failed(Problem.DAMAGED), flow.shown)
            assertEquals(name, 1, flow.memory.refusals)
            assertEquals(name, Action.REFETCH, flow.resumed(pack = NONE, downloaded = false, came = Came.OPENED))
            assertEquals(name, Action.NOTHING, flow.resumed(pack = NONE, downloaded = false, came = Came.OPENED))
            flow.removed()
            flow.delivery(Delivery.COMPLETED, 0, 0, 0, pack = NONE, foreground = false, answer = false)
            assertEquals(name, Action.REMOVE, flow.imported(refused(why), pack = NONE))
            assertEquals(name, Shown.Failed(Problem.BROKEN), flow.shown)
            assertEquals(name, 2, flow.memory.refusals)
            assertEquals(name, Action.NOTHING, flow.resumed(pack = NONE, downloaded = false, came = Came.GATE))
        }
    }

    @Test
    fun `the removal's not installed during a refetch is no failure, and no second refetch starts`() {
        start(downloaded = true)
        flow.imported(damaged, pack = NONE)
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
        flow.imported(damaged, pack = NONE)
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
        flow.imported(ImportResult.Imported(manifest, null), pack = CURRENT)
        assertEquals(Memory(fetched = true, refusals = 0), flow.memory)
        // a later process: verification judged the pack damaged, Play's copy is gone
        val next = BundledPackFlow()
        assertEquals(Action.NOTHING, next.started(pack = NONE, downloaded = false, memory = flow.memory))
        assertEquals(Shown.Failed(Problem.OTHER), next.shown)
        assertEquals(Action.FETCH_TOLD, next.resumed(pack = NONE, downloaded = false, came = Came.OPENED))
    }

    @Test
    fun `the first download is remembered once Play delivers it`() {
        assertEquals(Action.FETCH, start())
        assertEquals(Memory(), flow.memory)
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED, answer = true))
        assertEquals(Memory(fetched = true, refusals = 0), flow.memory)
    }

    @Test
    fun `the memory kept is this version's and this install's only`() {
        val kept = Memory(fetched = true, refusals = 2, declined = true, noRoom = true)
        assertEquals(kept, Memory.of(6152, 6152, 70, 70, kept))
        assertEquals(Memory(), Memory.of(6142, 6152, 70, 70, kept))
        assertEquals("another install's", Memory(), Memory.of(6152, 6152, 60, 70, kept))
        assertEquals(Memory(), Memory.of(0, 6152, 0, 70, Memory()))
        assertEquals(Memory(fetched = true, refusals = 0), Memory.of(6152, 6152, 70, 70, Memory(fetched = true, refusals = -1)))
    }

    @Test
    fun `a refusal kept from an earlier process downloads nothing by itself, and one more offers nothing`() {
        assertEquals(Action.NOTHING, start(memory = Memory(fetched = true, refusals = 1)))
        assertEquals(Shown.Failed(Problem.DAMAGED), flow.shown)
        assertEquals(Action.REFETCH, resume())
        val again = BundledPackFlow()
        assertEquals(Action.NOTHING, again.started(pack = NONE, downloaded = false, memory = Memory(fetched = true, refusals = 2)))
        assertEquals(Shown.Failed(Problem.BROKEN), again.shown)
        assertEquals(Action.NOTHING, again.resumed(pack = NONE, downloaded = false, came = Came.GATE))
    }

    @Test
    fun `a copy imported in the end forgets the refusals`() {
        start(downloaded = true, memory = Memory(fetched = true, refusals = 1))
        flow.imported(ImportResult.Imported(manifest, null), pack = CURRENT)
        assertEquals(0, flow.memory.refusals)
    }

    @Test
    fun `a copy with no pack in it counts as a refusal while the keyboard cannot type`() {
        start(downloaded = true)
        assertEquals(Action.REMOVE, flow.imported(null, pack = NONE))
        assertEquals(Shown.Failed(Problem.DAMAGED), flow.shown)
    }

    @Test
    fun `a refused update of a usable pack is dropped, nothing counted`() {
        start(pack = CURRENT, downloaded = true)
        assertEquals(Action.REMOVE, flow.imported(damaged, pack = CURRENT))
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(0, flow.memory.refusals)
    }

    // the next process of the same app version
    private fun next(pack: Standing = OLDER, downloaded: Boolean = false) = BundledPackFlow().let { it to it.started(pack, downloaded, flow.memory) }

    private val noSpace = refused(Refusal.NoSpace(315, 10))

    @Test
    fun `an older pack is replaced once the app opens, its size told, and Play's copy removed`() {
        assertEquals(Action.NOTHING, start(OLDER))
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(Action.FETCH_TOLD, resume(OLDER))
        assertEquals(Action.NOTHING, resume(OLDER))
        play(Delivery.DOWNLOADING, pack = OLDER, done = 1, total = 4)
        assertEquals(Shown.Downloading(25), flow.shown)
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED, pack = OLDER))
        assertEquals(Action.REMOVE, flow.imported(ImportResult.Imported(manifest, null), CURRENT))
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(Action.NOTHING, resume(CURRENT))
    }

    @Test
    fun `over an older pack Play's dialog is shown for a wait and for its confirmation`() {
        for (wait in listOf(Delivery.WAITING_FOR_WIFI, Delivery.REQUIRES_USER_CONFIRMATION)) {
            val flow = BundledPackFlow()
            flow.started(OLDER, downloaded = false, memory = Memory())
            flow.resumed(OLDER, downloaded = false, came = Came.OPENED)
            assertEquals(Action.CONFIRM, flow.delivery(wait, 0, 0, 0, OLDER, foreground = true, answer = true))
        }
    }

    @Test
    fun `a no over an older pack is kept across processes till the page's row is tapped`() {
        start(OLDER)
        resume(OLDER)
        play(Delivery.REQUIRES_USER_CONFIRMATION, pack = OLDER, foreground = true, answer = true)
        flow.confirmed(accepted = false)
        assertEquals(Action.NOTHING, resume(OLDER))
        val (later, atStart) = next()
        assertEquals(Action.NOTHING, atStart)
        assertEquals(Action.NOTHING, later.resumed(OLDER, downloaded = false, came = Came.OPENED))
        assertEquals(Action.NOTHING, later.delivery(Delivery.WAITING_FOR_WIFI, 0, 0, 0, OLDER, foreground = true, answer = false))
        assertEquals(Shown.WaitingForWifi, later.shown)
        assertEquals(Action.CONFIRM, later.resumed(OLDER, downloaded = false, came = Came.ROW))
        assertEquals(false, later.memory.declined)
        // with nothing under way the tap downloads
        assertEquals(Action.FETCH_TOLD, next().first.resumed(OLDER, downloaded = false, came = Came.ROW))
    }

    @Test
    fun `a no over an older pack does not hold once none is usable`() {
        val (later, _) = BundledPackFlow().let { it to it.started(NONE, downloaded = false, memory = Memory(declined = true)) }
        assertEquals(Action.CONFIRM, later.delivery(Delivery.WAITING_FOR_WIFI, 0, 0, 0, NONE, foreground = true, answer = true))
    }

    @Test
    fun `a failed download over an older pack is not repeated at each opening, a tap or the next process does`() {
        start(OLDER)
        resume(OLDER)
        play(Delivery.FAILED, errorCode = -6, pack = OLDER)
        assertEquals(Shown.Failed(Problem.NETWORK), flow.shown)
        assertEquals(Action.NOTHING, resume(OLDER))
        assertEquals(Action.FETCH_TOLD, resume(OLDER, tapped = true))
        assertEquals(Action.FETCH_TOLD, next().first.resumed(OLDER, downloaded = false, came = Came.OPENED))
    }

    @Test
    fun `a process gone after the download imports at the next start, one gone after the import removes the copy`() {
        start(OLDER)
        resume(OLDER)
        val (later, atStart) = next(OLDER, downloaded = true)
        assertEquals(Action.IMPORT, atStart)
        // killed in the import: the copy is still there, and so is the older pack
        assertEquals(Action.IMPORT, BundledPackFlow().started(OLDER, downloaded = true, memory = later.memory))
        // killed between the import and the removal
        val last = BundledPackFlow()
        assertEquals(Action.IMPORT, last.started(CURRENT, downloaded = true, memory = later.memory))
        assertEquals(Action.REMOVE, last.imported(null, CURRENT))
    }

    @Test
    fun `no room for a download over an older pack asks nothing of Play, and goes on once there is`() {
        start(OLDER)
        assertEquals(Action.FETCH_TOLD, resume(OLDER))
        assertEquals(Action.REFETCH, flow.noRoom(OLDER, downloaded = false, Delivery.NOT_INSTALLED))
        flow.removed()
        assertEquals(Action.NOTHING, flow.noRoom(OLDER, downloaded = false, Delivery.NOT_INSTALLED))
        assertEquals(Shown.Failed(Problem.NO_SPACE), flow.shown)
        assertEquals(Action.FETCH_TOLD, resume(OLDER))
        play(Delivery.PENDING, pack = OLDER, answer = true)
        assertEquals(Shown.Downloading(null), flow.shown)
    }

    @Test
    fun `no room for the import over an older pack keeps Play's copy for this process, tried at each opening`() {
        start(OLDER, downloaded = true)
        assertEquals(Action.NOTHING, flow.imported(noSpace, OLDER))
        assertEquals(Shown.Failed(Problem.NO_SPACE), flow.shown)
        assertEquals(Action.IMPORT, resume(OLDER, downloaded = true))
        assertEquals(Action.REMOVE, flow.imported(ImportResult.Imported(manifest, null), CURRENT))
        assertEquals(false, flow.memory.noRoom)
    }

    @Test
    fun `Play's copy still without room at the next start is removed, and downloaded again only on a tap`() {
        start(OLDER, downloaded = true)
        flow.imported(noSpace, OLDER)
        val (later, atStart) = next(OLDER, downloaded = true)
        assertEquals(Action.IMPORT, atStart)
        assertEquals(Action.REMOVE, later.imported(noSpace, OLDER))
        assertEquals(Shown.Failed(Problem.NO_SPACE), later.shown)
        assertEquals(Action.NOTHING, later.resumed(OLDER, downloaded = false, came = Came.OPENED))
        assertEquals(Action.FETCH_TOLD, later.resumed(OLDER, downloaded = false, came = Came.ROW))
        later.delivery(Delivery.COMPLETED, 0, 0, 0, OLDER, foreground = true, answer = false)
        // the user asked for this one: it has this process to fit in
        assertEquals(Action.NOTHING, later.imported(noSpace, OLDER))
    }

    @Test
    fun `a refused copy over an older pack is not downloaded again by itself, once more on a tap, then broken`() {
        start(OLDER, downloaded = true)
        assertEquals(Action.REMOVE, flow.imported(damaged, OLDER))
        assertEquals(Shown.Failed(Problem.DAMAGED), flow.shown)
        assertEquals(Action.NOTHING, resume(OLDER))
        assertEquals(Action.NOTHING, next().first.resumed(OLDER, downloaded = false, came = Came.OPENED))
        assertEquals(Action.REFETCH, resume(OLDER, tapped = true))
        flow.removed()
        play(Delivery.COMPLETED, pack = OLDER)
        // a copy no newer than the pack in use counts as refused too, or it would be downloaded for ever
        assertEquals(Action.REMOVE, flow.imported(null, OLDER))
        assertEquals(Shown.Failed(Problem.BROKEN), flow.shown)
        assertEquals(Action.NOTHING, resume(OLDER, tapped = true))
    }

    @Test
    fun `a pack the user put back after the replacement stays, the newer one only offered`() {
        start(OLDER, downloaded = true)
        flow.imported(ImportResult.Imported(manifest, null), CURRENT)
        val (later, atStart) = next()
        assertEquals(Action.NOTHING, atStart)
        assertEquals(Action.NOTHING, later.resumed(OLDER, downloaded = false, came = Came.OPENED))
        assertEquals(Action.FETCH_TOLD, later.resumed(OLDER, downloaded = false, came = Came.ROW))
    }

    @Test
    fun `without room what an earlier app version left goes first, once a process, then the download is tried again`() {
        start(OLDER)
        assertEquals(Action.FETCH_TOLD, resume(OLDER))
        assertEquals(Action.REFETCH, flow.noRoom(OLDER, downloaded = false, Delivery.NOT_INSTALLED))
        // while it is removed nothing else starts, and its report is no failure
        assertEquals(Action.NOTHING, resume(OLDER, tapped = true))
        assertEquals(Action.NOTHING, play(Delivery.NOT_INSTALLED, pack = OLDER))
        assertEquals(Shown.Idle, flow.shown)
        flow.removed()
        play(Delivery.PENDING, pack = OLDER, answer = true)
        play(Delivery.FAILED, errorCode = -6, pack = OLDER)
        assertEquals(Action.FETCH_TOLD, resume(OLDER, tapped = true))
        assertEquals("removed once", Action.SAY_NO_ROOM, flow.noRoom(OLDER, downloaded = false, Delivery.FAILED))
        assertEquals(Memory(), flow.memory)
    }

    @Test
    fun `without room nothing is removed while Play writes the pack, nor once it is there`() {
        for (writing in listOf(Delivery.PENDING, Delivery.DOWNLOADING, Delivery.TRANSFERRING)) {
            val flow = BundledPackFlow()
            flow.started(OLDER, downloaded = false, memory = Memory())
            flow.resumed(OLDER, downloaded = false, came = Came.OPENED)
            assertEquals("$writing", Action.FETCH_ANYWAY, flow.noRoom(OLDER, downloaded = false, writing))
        }
        start(OLDER)
        resume(OLDER)
        assertEquals("Play did not answer: it may be writing", Action.NOTHING, flow.noRoom(OLDER, downloaded = false, null))
        assertEquals(Shown.Failed(Problem.NO_SPACE), flow.shown)
        resume(OLDER)
        assertEquals("asked again once it does", Action.REFETCH, flow.noRoom(OLDER, downloaded = false, Delivery.UNKNOWN))
        start(OLDER)
        assertEquals(Action.IMPORT, flow.noRoom(OLDER, downloaded = true, Delivery.NOT_INSTALLED))
        assertEquals("one import", Action.NOTHING, flow.noRoom(OLDER, downloaded = true, Delivery.NOT_INSTALLED))
    }

    @Test
    fun `without room and without a usable pack the download is left to Play's answer`() {
        start(memory = Memory(fetched = true))
        assertEquals(Action.FETCH_TOLD, resume())
        assertEquals(Action.REFETCH, flow.noRoom(NONE, downloaded = false, Delivery.NOT_INSTALLED))
        flow.removed()
        assertEquals(Action.FETCH_ANYWAY, flow.noRoom(NONE, downloaded = false, Delivery.NOT_INSTALLED))
    }

    @Test
    fun `the missing room is said for a tap alone, and not while the download or the import it asked for is under way`() {
        start(OLDER)
        assertEquals(Action.FETCH_TOLD, resume(OLDER, tapped = true))
        assertEquals(Action.REFETCH, flow.noRoom(OLDER, downloaded = false, Delivery.NOT_INSTALLED))
        play(Delivery.NOT_INSTALLED, pack = OLDER)
        flow.removed()
        assertEquals(Action.SAY_NO_ROOM, flow.noRoom(OLDER, downloaded = false, Delivery.NOT_INSTALLED))
        resume(OLDER)
        assertEquals("opened, not tapped", Action.NOTHING, flow.noRoom(OLDER, downloaded = false, Delivery.NOT_INSTALLED))

        assertEquals(Action.FETCH_TOLD, resume(OLDER, tapped = true))
        play(Delivery.DOWNLOADING, pack = OLDER, done = 1, total = 2)
        assertEquals(Action.SHOW_PROGRESS, resume(OLDER, tapped = true))
        assertEquals(Action.IMPORT, play(Delivery.COMPLETED, pack = OLDER))
        assertEquals(Action.SHOW_PROGRESS, resume(OLDER, downloaded = true, tapped = true))
        assertEquals("long after the tap", Action.NOTHING, flow.imported(noSpace, OLDER))
        assertEquals(Action.IMPORT, resume(OLDER, downloaded = true, tapped = true))
        assertEquals(Action.SAY_NO_ROOM, flow.imported(noSpace, OLDER))
    }

    @Test
    fun `an old gate intent is no tap once a pack types`() {
        // declined, then the activity remade with the gate's intent
        val kept = Memory(fetched = true, declined = true)
        start(OLDER, memory = kept)
        assertEquals(Action.NOTHING, flow.resumed(OLDER, downloaded = false, came = Came.GATE))
        assertEquals(kept, flow.memory)
        // a pack the user put back
        val back = BundledPackFlow()
        back.started(OLDER, downloaded = false, memory = Memory(fetched = true))
        assertEquals(Action.NOTHING, back.resumed(OLDER, downloaded = false, came = Came.GATE))
        assertEquals(Action.FETCH_TOLD, back.resumed(OLDER, downloaded = false, came = Came.ROW))
    }

    @Test
    fun `a download canceled over an older pack is a no, without one a failure`() {
        start(OLDER)
        resume(OLDER)
        play(Delivery.DOWNLOADING, pack = OLDER, done = 1, total = 4)
        play(Delivery.CANCELED, pack = OLDER)
        assertEquals(Shown.Idle, flow.shown)
        assertEquals(true, flow.memory.declined)
        assertEquals(Action.NOTHING, next().first.resumed(OLDER, downloaded = false, came = Came.OPENED))
        assertEquals(Action.FETCH_TOLD, resume(OLDER, tapped = true))

        val none = BundledPackFlow()
        none.started(NONE, downloaded = false, memory = Memory())
        none.delivery(Delivery.CANCELED, 0, 0, 0, NONE, foreground = false, answer = false)
        assertEquals(Shown.Failed(Problem.OTHER), none.shown)
        assertEquals(false, none.memory.declined)
    }

    @Test
    fun `storage filled up during the import is no damaged copy`() {
        val unread = refused(Refusal.Unreadable("No space left on device"))
        for (pack in listOf(NONE, OLDER)) {
            val flow = BundledPackFlow()
            flow.started(pack, downloaded = true, memory = Memory())
            assertEquals("$pack", Action.NOTHING, flow.imported(unread, pack, short = true))
            assertEquals("$pack", Shown.Failed(Problem.NO_SPACE), flow.shown)
            assertEquals("$pack", 0, flow.memory.refusals)
        }
        start(OLDER, downloaded = true)
        assertEquals("with room it is", Action.REMOVE, flow.imported(unread, OLDER, short = false))
        assertEquals(1, flow.memory.refusals)
    }
}
