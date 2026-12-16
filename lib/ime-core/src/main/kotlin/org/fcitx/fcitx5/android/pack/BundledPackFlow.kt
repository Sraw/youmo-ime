/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

/**
 * The Play build's text pack (Google Play's fast-follow asset pack) as a state machine: Play's reports, the import's result
 * and the app coming to the front go in; what the keyboard's gate shows and what the app does next come out.
 * [usable]: a text pack the keyboard types with is on the shelf. Not thread-safe: the caller holds one lock around it.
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

        /** Play's copy was refused by the import and removed: the user is told the size and opens the app to download it again. */
        DAMAGED,

        /** Play's copy was refused by the import twice: only an update of the app (or a picked pack) helps. */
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

        /** Import Play's copy, if Play has one. */
        IMPORT,
        FETCH,

        /** Import Play's copy if there is one, else fetch, its size said first. */
        RETRY,
        REMOVE,

        /** Remove Play's copy, then fetch once that is done, its size said first. */
        REFETCH,

        /** Play's own dialog: mobile data, or its confirmation. */
        CONFIRM,

        /** Say how far the download is (the user came from the gate). */
        SHOW_PROGRESS,
    }

    var shown: Shown = Shown.Idle
        private set

    /** The download's size in bytes as Play last said, 0 till then: told before the app asks for it again. */
    var size = 0L
        private set

    private var started = false

    // Play's dialog was shown for this wait; cleared when the wait ends or the user comes from the gate
    private var asked = false

    // the user said no to it: not asked again till they tap the gate
    private var declined = false

    // a broken copy is downloaded again once a process: a damaged download heals, a broken build does not loop
    private var refetched = false

    // a fetch this asked for has not answered yet, or an import runs: no second one of either
    private var fetching = false
    private var importing = false

    fun started(usable: Boolean, downloaded: Boolean): Action {
        started = true
        return when {
            downloaded -> import()
            !usable -> {
                shown = Shown.Downloading(null)
                fetching = true
                Action.FETCH
            }
            else -> Action.NOTHING
        }
    }

    /** Play's report, from its listener or a fetch's answer; [foreground]: an activity of the app is resumed to show a dialog on. */
    fun delivery(status: Delivery, done: Long, total: Long, errorCode: Int, usable: Boolean, foreground: Boolean): Action {
        if (total > 0) size = total
        if (status != Delivery.WAITING_FOR_WIFI && status != Delivery.REQUIRES_USER_CONFIRMATION) asked = false
        return when (status) {
            Delivery.PENDING, Delivery.DOWNLOADING -> show(Shown.Downloading(BundledPack.percent(done, total)))
            Delivery.TRANSFERRING -> show(Shown.Installing)
            // the listener and a fetch's answer may both say it: one import
            Delivery.COMPLETED -> if (importing) Action.NOTHING else import()
            Delivery.WAITING_FOR_WIFI -> show(Shown.WaitingForWifi).let { confirm(usable, foreground) }
            Delivery.REQUIRES_USER_CONFIRMATION -> show(Shown.NeedsConfirmation).let { confirm(usable, foreground) }
            Delivery.FAILED, Delivery.CANCELED -> {
                fetching = false
                show(Shown.Failed(Problem.of(errorCode)))
            }
            // the answer to a fetch: Play took nothing on (after a removal the listener says it too, and is let be)
            Delivery.NOT_INSTALLED, Delivery.UNKNOWN -> if (fetching) {
                fetching = false
                show(Shown.Failed(Problem.OTHER))
            } else {
                Action.NOTHING
            }
        }
    }

    fun fetchFailed(errorCode: Int) {
        fetching = false
        shown = Shown.Failed(Problem.of(errorCode))
    }

    /** Play said it had the pack, but has no copy now (removed after an import): nothing to import. */
    fun missing() {
        importing = false
        fetching = false
        shown = Shown.Idle
    }

    /** After an import of Play's copy: [result] null when there was nothing to do or no pack in it. */
    fun imported(result: ImportResult?, usable: Boolean): Action {
        importing = false
        fetching = false
        val refusal = (result as? ImportResult.Refused)?.why
        return when {
            // checked before any copying: trying again when the app is opened costs nothing. With a usable pack Play's copy
            // stays till the next start's import, which may find room
            refusal is Refusal.NoSpace -> show(Shown.Failed(Problem.NO_SPACE))
            usable -> show(Shown.Idle).let { Action.REMOVE }
            // a big download the app asks for itself waits for the user, its size told
            !refetched -> {
                refetched = true
                show(Shown.Failed(Problem.DAMAGED)).let { Action.REMOVE }
            }
            else -> show(Shown.Failed(Problem.BROKEN)).let { Action.REMOVE }
        }
    }

    /** An activity of the app came to the front; [fromGate]: opened by a tap on the keyboard's gate. */
    fun resumed(usable: Boolean, fromGate: Boolean): Action {
        if (fromGate) {
            declined = false
            asked = false
        }
        if (!started || usable) return Action.NOTHING
        return when (val s = shown) {
            Shown.WaitingForWifi, Shown.NeedsConfirmation -> confirm(usable, foreground = true)
            is Shown.Failed -> when (s.problem) {
                Problem.BROKEN -> Action.NOTHING
                Problem.DAMAGED -> retry(Action.REFETCH)
                else -> retry(Action.RETRY)
            }
            Shown.Idle -> retry(Action.RETRY)
            is Shown.Downloading, Shown.Installing -> if (fromGate) Action.SHOW_PROGRESS else Action.NOTHING
        }
    }

    /** Play's dialog closed: [accepted] or not. */
    fun confirmed(accepted: Boolean) {
        if (!accepted) declined = true
    }

    /** A [Action.CONFIRM] found no activity to show on any more: asked at the next chance. */
    fun notAsked() {
        asked = false
    }

    private fun show(s: Shown): Action {
        shown = s
        return Action.NOTHING
    }

    private fun confirm(usable: Boolean, foreground: Boolean): Action {
        val wanted = !usable && foreground
        if (!wanted || asked || declined) return Action.NOTHING
        asked = true
        return Action.CONFIRM
    }

    private fun import(): Action {
        shown = Shown.Installing
        importing = true
        fetching = false
        return Action.IMPORT
    }

    private fun retry(action: Action): Action {
        if (fetching || importing) return Action.NOTHING
        // a retry may import Play's copy instead: its result ends it as well as Play's answer
        fetching = true
        return action
    }
}
