/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import java.io.File
import java.io.InputStream

sealed class PackStatus {
    object Missing : PackStatus()

    class Ready(val manifest: PackManifest) : PackStatus()

    /** This APK cannot use it: a pack of [needed]'s formats, at least its engine's version, wanted. */
    class NeedsUpdate(val manifest: PackManifest, val needed: PackRequirement) : PackStatus()

    /** Of a newer format or another engine than this APK reads: the app needs updating, not the pack. */
    class NeedsNewerApp(val manifest: PackManifest, val needed: PackRequirement) : PackStatus()

    /** Its files no longer match [manifest]: marked in its generation, not used until imported again. */
    class Damaged(val manifest: PackManifest) : PackStatus()
}

/** The installed pack's, usable or not; null: none. */
val PackStatus.manifest: PackManifest?
    get() = when (this) {
        PackStatus.Missing -> null
        is PackStatus.Ready -> manifest
        is PackStatus.NeedsUpdate -> manifest
        is PackStatus.NeedsNewerApp -> manifest
        is PackStatus.Damaged -> manifest
    }

enum class VerifyDue {
    NONE,

    /** The first start after an import. */
    UNVERIFIED,

    /** Or at a time the clock has not reached. */
    STALE,
}

sealed class Refusal {
    /** No manifest and signature first, or a manifest that does not read. */
    class NotAPack(val detail: String) : Refusal()

    /** [key]: the manifest's name of its key. */
    class BadSignature(val key: String) : Refusal()

    class BadFile(val path: String) : Refusal()

    class Incompatible(val manifest: PackManifest, val needed: PackRequirement) : Refusal()

    class NoSpace(val need: Long, val free: Long) : Refusal()

    class Unreadable(val detail: String) : Refusal()

    /** A pack this build reads but this phone cannot run ([EngineSupport]); refused before anything is copied or replaced. */
    class Unsupported(val manifest: PackManifest, val reason: Reason) : Refusal() {
        /** [RUNTIME]: this APK cannot load the engine's native code (none in an x86_64 build), whatever the phone. */
        enum class Reason { CPU, MEMORY, RUNTIME }
    }
}

/** Whether this phone runs a pack's engine: null if it does, else why not. */
fun interface EngineSupport {
    fun refusal(engine: String): Refusal.Unsupported.Reason?

    companion object {
        /** Fun-ASR-Nano: the enhanced voice pack's engine. */
        const val FUN = "fun"
    }
}

/**
 * What importing a pack would replace. [crossEngine]: another engine in the same slot, whose versions are not compared;
 * [older]: the same engine at a lower version. The user is asked if either holds.
 */
class Replacing(val installed: PackManifest, val crossEngine: Boolean, val older: Boolean) {
    val asks: Boolean get() = crossEngine || older
}

sealed class ImportResult {
    class Imported(val manifest: PackManifest, val replaced: PackManifest?) : ImportResult()

    class AlreadyThere(val manifest: PackManifest) : ImportResult()

    class Refused(val why: Refusal) : ImportResult()

    /** Kept as the user asked (a newer one, or another engine's): nothing copied. */
    class KeptNewer(val manifest: PackManifest, val installed: PackManifest) : ImportResult()
}

/**
 * The imported packs and their import. A pack is `<id>/<generation>/` under a device-protected root; `<id>/current` names
 * the one in use, replaced atomically.
 */
interface Shelf {
    fun status(kind: PackKind): PackStatus

    fun dir(kind: PackKind): File?

    /** Null if not read through since its import. */
    fun verifiedAt(kind: PackKind): Long?

    fun due(kind: PackKind): VerifyDue

    fun load(tidy: Boolean = true)

    fun tidy()

    fun sweep()

    /** True where the read found the pack damaged. */
    fun verify(kind: PackKind): Boolean

    fun replacing(manifest: PackManifest): Replacing?

    /** [input] is not closed. */
    fun import(input: InputStream, progress: (copied: Long, total: Long) -> Unit = { _, _ -> }): ImportResult

    fun installed(kind: PackKind): PackManifest?

    /** Only the head read and checked as ours; null where [import] would refuse. [input] is not closed. */
    fun manifestOf(input: InputStream): PackManifest?
}

object PackShelf {
    /** Kept free beyond a pack's size: the phone's own need, the engine's user files growing. */
    const val DEFAULT_MARGIN = 32L shl 20
}
