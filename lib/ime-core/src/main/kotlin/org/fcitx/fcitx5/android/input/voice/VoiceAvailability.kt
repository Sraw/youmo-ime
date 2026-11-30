/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.PackStatus

/** Whether voice input can run with the voice pack as it is: the 语音输入 page greys its settings and the home row says why. */
sealed class VoiceAvailability {

    data class Usable(val enhanced: Boolean) : VoiceAvailability()

    /** [version]: the pack version wanted ([Reason.NEEDS_UPDATE]) or the one installed ([Reason.NEEDS_APP]); 0 for the rest. */
    data class Unusable(val reason: Reason, val version: Int = 0) : VoiceAvailability()

    enum class Reason { MISSING, NEEDS_UPDATE, DAMAGED, NEEDS_APP, ENHANCED_UNLOADABLE }

    /** The card over the page, [version] as [Unusable]'s: [importing] any pack's import going on, whose page shows its progress. */
    data class Card(val reason: Reason, val version: Int, val importing: Boolean) {
        /** Only for no pack at all, and not while one is being imported: the rest go to 资源包, which says the same. */
        val offersImport: Boolean get() = reason == Reason.MISSING && !importing
    }

    val usable: Boolean get() = this is Usable

    /** None while it can run, whatever is being imported. */
    fun card(importing: Boolean): Card? = (this as? Unusable)?.let { Card(it.reason, it.version, importing) }

    companion object {
        /** Whether [of] waits on the runtime's load: only the enhanced pack, in, runs it. */
        fun runsEnhanced(status: PackStatus): Boolean = status is PackStatus.Ready && status.manifest.engine == EngineSupport.FUN

        /** [funLoads] null: not read yet, taken as loading, so a page never greys then lights up again. */
        fun of(status: PackStatus, funLoads: Boolean?): VoiceAvailability = when (status) {
            PackStatus.Missing -> Unusable(Reason.MISSING)
            is PackStatus.NeedsUpdate -> Unusable(Reason.NEEDS_UPDATE, status.needed.oldest(status.manifest))
            is PackStatus.NeedsNewerApp -> Unusable(Reason.NEEDS_APP, status.manifest.version)
            is PackStatus.Damaged -> Unusable(Reason.DAMAGED)
            is PackStatus.Ready -> when {
                !runsEnhanced(status) -> Usable(enhanced = false)
                funLoads == false -> Unusable(Reason.ENHANCED_UNLOADABLE)
                else -> Usable(enhanced = true)
            }
        }
    }
}
