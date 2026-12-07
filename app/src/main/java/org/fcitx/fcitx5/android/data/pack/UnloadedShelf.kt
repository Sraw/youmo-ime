/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.Replacing
import org.fcitx.fcitx5.android.pack.Shelf
import org.fcitx.fcitx5.android.pack.VerifyDue
import timber.log.Timber
import java.io.File
import java.io.InputStream

/** The shelf when the engine library that reads packs did not load: nothing installed, every import refused. */
internal class UnloadedShelf(private val why: Throwable) : Shelf {
    init {
        Timber.e(why, "packs: the shelf did not open")
    }

    override fun status(kind: PackKind): PackStatus = PackStatus.Missing

    override fun dir(kind: PackKind): File? = null

    override fun verifiedAt(kind: PackKind): Long? = null

    override fun due(kind: PackKind): VerifyDue = VerifyDue.NONE

    override fun load(tidy: Boolean) = Unit

    override fun tidy() = Unit

    override fun sweep() = Unit

    override fun verify(kind: PackKind): Boolean = false

    override fun usable(manifest: PackManifest): Boolean = false

    override fun replacing(manifest: PackManifest): Replacing? = null

    override fun import(input: InputStream, progress: (copied: Long, total: Long) -> Unit): ImportResult =
        ImportResult.Refused(Refusal.Unreadable("the engine library did not load: ${why.message ?: why.javaClass.simpleName}"))

    override fun installed(kind: PackKind): PackManifest? = null

    override fun manifestOf(input: InputStream): PackManifest? = null
}
