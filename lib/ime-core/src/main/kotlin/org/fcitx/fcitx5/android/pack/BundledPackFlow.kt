/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.pack.BundledPack.Standing

/**
 * The Play build's text pack (Google Play's fast-follow asset pack) as a state machine: Play's reports, the import's result
 * and the app coming to the front go in; what the keyboard's gate shows and what the app does next come out.
 * [Standing]: the pack on the shelf beside the one the app ships; [downloaded]: Play has a copy to import.
 * Only the first download with no usable pack is the app's own; any other waits for the user to open the app and is told
 * its size first. Over an older pack that types, it is asked for once a process, and after a no, a refused copy or one that
 * did not fit only from the 资源包 page.
 * Not thread-safe: the caller holds one lock around it.
 */
class BundledPackFlow {

    /** Play's `AssetPackStatus`, by its values. */
    enum class Delivery(val code: Int) {
        UNKNOWN(0), PENDING(1), DOWNLOADING(2), TRANSFERRING(3), COMPLETED(4), FAILED(5), CANCELED(6), WAITING_FOR_WIFI(7),
        NOT_INSTALLED(8), REQUIRES_USER_CONFIRMATION(9);

        companion object {
            fun of(code: Int) = entries.firstOrNull { it.code == code } ?: UNKNOWN
        }
    }

    enum class Problem {
        NO_SPACE, NETWORK,

        /** Play's copy was refused by the import and removed: the user may download it again from the app, once. */
        DAMAGED,

        /** Refused again after that: only an update of the app (or a picked pack) helps. */
        BROKEN,
        OTHER;

        companion object {
            // Play's AssetPackErrorCode values
            private const val NETWORK_ERROR = -6
            private const val INSUFFICIENT_STORAGE = -10

            fun of(errorCode: Int) = when (errorCode) {
                INSUFFICIENT_STORAGE -> NO_SPACE
                NETWORK_ERROR -> NETWORK
                else -> OTHER
            }
        }
    }

    sealed interface Shown {
        data object Idle : Shown

        data class Downloading(val percent: Int?) : Shown

        data object WaitingForWifi : Shown

        /** Play must confirm first: the app was not installed by Play, or Play must update itself. */
        data object NeedsConfirmation : Shown

        data object Installing : Shown

        data class Failed(val problem: Problem) : Shown
    }

    enum class Action {
        NOTHING,

        /** Import Play's copy. */
        IMPORT,

        /** The first download, at the start with no usable pack. */
        FETCH,

        /** A download the user opened the app for: its size said first. */
        FETCH_TOLD,

        /** The same with little room: Play writes it already, or its answer says whether it fits. */
        FETCH_ANYWAY,
        REMOVE,

        /** Remove what Play keeps (a refused copy, or an earlier app version's), call [removed] once that is done, then [FETCH_TOLD]. */
        REFETCH,

        /** Play's own dialog: mobile data, or its confirmation. */
        CONFIRM,

        /** Say how far the download is (the user came from the gate). */
        SHOW_PROGRESS,

        /** Say how much room is missing (the user just asked for the pack). */
        SAY_NO_ROOM,
    }

    /** What brought the app to the front, or the user back to it. */
    enum class Came {
        OPENED,

        /** The keyboard's gate. An activity remade by the system has its intent again, long after the tap. */
        GATE,

        /** A tap on the 资源包 page's row. */
        ROW,
    }

    /**
     * What a process leaves the next of this app version: whether Play's copy was ever imported or downloaded (the app's own
     * download is the first only), how many copies the import refused (one more download is offered, then none), whether
     * the user said no to Play's dialog for a newer pack, and whether Play's copy did not fit beside the pack in use.
     */
    data class Memory(val fetched: Boolean = false, val refusals: Int = 0, val declined: Boolean = false, val noRoom: Boolean = false) {
        companion object {
            /**
             * The [stored] memory, if it is this [version]'s: an update starts afresh, its pack being another. Nor another
             * [install]'s (a restored backup, a phone-to-phone transfer), which says nothing of Play here.
             */
            fun of(storedVersion: Int, version: Int, storedInstall: Long, install: Long, stored: Memory) =
                if (storedVersion == version && storedInstall == install) stored.copy(refusals = stored.refusals.coerceAtLeast(0)) else Memory()
        }
    }

    var shown: Shown = Shown.Idle
        private set

    /** The download's size in bytes, 0 till Play says it: told before the app asks for the pack again. */
    var size = 0L
        private set

    /** Kept by the caller across processes, written before the action that follows a change is done. */
    var memory = Memory()
        private set

    private var started = false

    // the older pack's replacement was asked for in this process
    private var tried = false

    // the user tapped for the attempt under way, which has not reached Play's download yet
    private var tappedFor = false

    // what an earlier app version left with Play was removed, or looked for, in this process
    private var dropped = false

    // Play's copy did not fit in an earlier process either: it goes if it does not fit now
    private var lastChance = false

    // Play's dialog was shown for this wait; cleared when the wait ends or the user comes from the gate
    private var asked = false

    // the user said no to it: not asked again till they tap the gate or the 资源包 page's row
    private var declined = false

    // one download, one removal and one import at a time
    private var fetching = false

    /** Play said the download asked for is pending or under way; it was NOT_INSTALLED before, which says nothing. */
    private var underway = false
    private var removing = false

    /** A removal whose NOT_INSTALLED the listener has not said yet. */
    private var removalUnheard = false
    private var importing = false

    fun started(pack: Standing, downloaded: Boolean, memory: Memory): Action {
        started = true
        this.memory = memory
        declined = memory.declined && pack == Standing.OLDER
        lastChance = memory.noRoom
        return when {
            downloaded -> import()
            pack == Standing.CURRENT -> Action.NOTHING
            memory.refusals > 0 -> show(Shown.Failed(refused()))
            pack == Standing.OLDER -> Action.NOTHING
            // a pack that went bad after its import, or a download lost: the user is asked, as for any later download
            memory.fetched -> show(Shown.Failed(Problem.OTHER))
            else -> {
                shown = Shown.Downloading(null)
                fetching = true
                underway = false
                Action.FETCH
            }
        }
    }

    /**
     * Play's report: from its listener, or [answer] to a fetch (a pack Play takes nothing on is said only there; the listener
     * says NOT_INSTALLED after a removal too). [foreground]: an activity of the app is resumed to show a dialog on.
     */
    fun delivery(status: Delivery, done: Long, total: Long, errorCode: Int, pack: Standing, foreground: Boolean, answer: Boolean): Action {
        sized(total)
        if (status != Delivery.WAITING_FOR_WIFI && status != Delivery.REQUIRES_USER_CONFIRMATION) asked = false
        return when (status) {
            Delivery.PENDING, Delivery.DOWNLOADING -> {
                // Play's reports come in order: one of the new download's means the removal's is past
                if (!answer) removalUnheard = false
                tappedFor = false
                underway = fetching
                show(Shown.Downloading(BundledPack.percent(done, total)))
            }
            Delivery.TRANSFERRING -> show(Shown.Installing)
            // the listener and a fetch's answer may both say it: one import
            Delivery.COMPLETED -> if (importing) {
                Action.NOTHING
            } else {
                tappedFor = false
                import()
            }
            Delivery.WAITING_FOR_WIFI -> show(Shown.WaitingForWifi).let { confirm(pack, foreground) }
            Delivery.REQUIRES_USER_CONFIRMATION -> show(Shown.NeedsConfirmation).let { confirm(pack, foreground) }
            Delivery.FAILED -> failed(Problem.of(errorCode))
            Delivery.CANCELED -> canceled(errorCode, pack)
            Delivery.NOT_INSTALLED, Delivery.UNKNOWN -> when {
                answer -> failed(Problem.OTHER)
                // the listener's one report of a removal, which may come after the new fetch's answer
                removalUnheard -> {
                    removalUnheard = false
                    Action.NOTHING
                }
                // Play gave up a download under way
                underway -> failed(Problem.OTHER)
                else -> Action.NOTHING
            }
        }
    }

    // in Play's notification, by the user: a no, while there is a pack to type with
    private fun canceled(errorCode: Int, pack: Standing): Action {
        failed(Problem.of(errorCode))
        if (pack != Standing.OLDER) return Action.NOTHING
        confirmed(accepted = false)
        return show(Shown.Idle)
    }

    /** The download's size, from any of Play's states. */
    fun sized(total: Long) {
        if (total > 0) size = total
    }

    fun fetchFailed(errorCode: Int) {
        failed(Problem.of(errorCode))
    }

    /**
     * A [Action.FETCH_TOLD] found too little room for the download and its import; [play]: what Play says of the pack now, null with no answer.
     * An earlier app version's copy takes the room unseen (Play's library keeps it for weeks, and gives this version none):
     * it goes first, once a process. Then, over a pack that types, nothing is asked of Play till the app is opened again.
     */
    fun noRoom(pack: Standing, downloaded: Boolean, play: Delivery?): Action = when {
        // it landed meanwhile
        downloaded -> if (importing) Action.NOTHING else import()
        // Play writes it already, and a removal could take the copy just landed
        play == Delivery.PENDING || play == Delivery.DOWNLOADING || play == Delivery.TRANSFERRING -> Action.FETCH_ANYWAY
        !dropped && play != null -> {
            dropped = true
            refetch()
        }
        pack == Standing.NONE -> Action.FETCH_ANYWAY
        else -> {
            tried = false
            failed(Problem.NO_SPACE)
            sayNoRoom()
        }
    }

    private fun sayNoRoom(): Action {
        val told = tappedFor
        tappedFor = false
        return if (told) Action.SAY_NO_ROOM else Action.NOTHING
    }

    /** Play said it had the pack, but has no copy now (removed after an import): nothing to import. */
    fun missing() {
        importing = false
        shown = Shown.Idle
    }

    /** After an import of Play's copy: [result] null when there was nothing to do or no pack in it; [short]: no room for it now. */
    fun imported(result: ImportResult?, pack: Standing, short: Boolean = false): Action {
        importing = false
        val why = (result as? ImportResult.Refused)?.why
        // storage that filled up during the copy reads as a file that cannot be read: the copy is as good as before
        val noSpace = why is Refusal.NoSpace || (why is Refusal.Unreadable && short)
        return when {
            pack == Standing.CURRENT -> {
                if (result !is ImportResult.Refused) memory = memory.copy(refusals = 0, noRoom = false)
                show(Shown.Idle).let { Action.REMOVE }
            }
            // checked before any copying: trying again when the app is opened costs nothing
            noSpace && pack == Standing.NONE -> show(Shown.Failed(Problem.NO_SPACE))
            // the keyboard types without it: Play's copy is not kept past the next start's try
            noSpace -> {
                memory = memory.copy(noRoom = true)
                show(Shown.Failed(Problem.NO_SPACE)).let { if (lastChance) Action.REMOVE else sayNoRoom() }
            }
            else -> {
                memory = memory.copy(refusals = memory.refusals + 1)
                show(Shown.Failed(refused())).let { Action.REMOVE }
            }
        }
    }

    /** What Play kept is gone: its answer to the fetch that follows says how it goes. */
    fun removed() {
        removing = false
        fetching = true
        underway = false
    }

    /** An activity of the app came to the front, or the 资源包 page's row was tapped. */
    fun resumed(pack: Standing, downloaded: Boolean, came: Came): Action {
        // the gate shows only with no usable pack: with one, its intent is an old one
        val tapped = came == Came.ROW || (came == Came.GATE && pack == Standing.NONE)
        if (tapped) {
            declined = false
            asked = false
            lastChance = false
            if (memory.declined) memory = memory.copy(declined = false)
        }
        if (!started || pack == Standing.CURRENT) return Action.NOTHING
        return when (val s = shown) {
            Shown.WaitingForWifi, Shown.NeedsConfirmation -> confirm(pack, foreground = true)
            is Shown.Downloading, Shown.Installing -> if (tapped) Action.SHOW_PROGRESS else Action.NOTHING
            Shown.Idle, is Shown.Failed -> when {
                fetching || removing || importing -> Action.NOTHING
                pack == Standing.NONE || tapped || downloaded || newerWanted() -> {
                    tappedFor = tapped
                    again(s, downloaded)
                }
                else -> Action.NOTHING
            }
        }
    }

    // over a pack that types: once a process, and not after a no or a whole download that came to nothing
    private fun newerWanted() = !tried && !declined && !memory.fetched && memory.refusals == 0

    private fun again(s: Shown, downloaded: Boolean): Action {
        val problem = (s as? Shown.Failed)?.problem
        return when {
            problem == Problem.BROKEN -> Action.NOTHING
            downloaded -> import()
            problem == Problem.DAMAGED -> refetch()
            else -> fetchTold()
        }
    }

    private fun refetch(): Action {
        fetching = false
        removing = true
        removalUnheard = true
        return Action.REFETCH
    }

    /** Play's dialog closed: [accepted] or not. */
    fun confirmed(accepted: Boolean) {
        if (accepted) return
        declined = true
        memory = memory.copy(declined = true)
    }

    /** A [Action.CONFIRM] was not shown (no activity left, or Play had nothing to ask): asked at the next chance. */
    fun notAsked() {
        asked = false
    }

    private fun refused() = if (memory.refusals <= 1) Problem.DAMAGED else Problem.BROKEN

    private fun show(s: Shown): Action {
        shown = s
        return Action.NOTHING
    }

    private fun failed(problem: Problem): Action {
        fetching = false
        underway = false
        return show(Shown.Failed(problem))
    }

    private fun confirm(pack: Standing, foreground: Boolean): Action {
        val wanted = pack != Standing.CURRENT && foreground
        if (!wanted || asked || declined) return Action.NOTHING
        asked = true
        return Action.CONFIRM
    }

    private fun import(): Action {
        if (!memory.fetched) memory = memory.copy(fetched = true)
        shown = Shown.Installing
        importing = true
        fetching = false
        underway = false
        return Action.IMPORT
    }

    private fun fetchTold(): Action {
        tried = true
        fetching = true
        underway = false
        return Action.FETCH_TOLD
    }
}
