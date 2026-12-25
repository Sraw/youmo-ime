/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.engine.rs.ffi.PackInput
import org.fcitx.fcitx5.android.engine.rs.ffi.PackPorts
import org.fcitx.fcitx5.android.engine.rs.ffi.PackProgress
import org.fcitx.fcitx5.android.engine.rs.ffi.RsChunk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsImportResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPackEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPackManifest
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPackRequirement
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPackShelf
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPackStatus
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRefusal
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVerifyDue
import org.fcitx.fcitx5.android.engine.rs.ffi.packEngineRefusal
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackShelf
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.Replacing
import org.fcitx.fcitx5.android.pack.Shelf
import org.fcitx.fcitx5.android.pack.VerifyDue
import java.io.File
import java.io.IOException
import java.io.InputStream

/** [Shelf] on `youmo-pack`'s, the one every platform checks and installs packs with. */
class RustPackShelf(
    root: File,
    trusted: List<ByteArray>,
    private val requirements: Map<PackKind, PackRequirement>,
    margin: Long = PackShelf.DEFAULT_MARGIN,
    clock: () -> Long = System::currentTimeMillis,
    support: EngineSupport = EngineSupport { null },
) : Shelf {
    private val shelf = RsPackShelf(
        root.path,
        trusted,
        requirements.map { (kind, r) ->
            RsPackRequirement(
                kind.id, r.formats.first, r.formats.last, r.minVersion,
                r.engineFormats.mapValues { (_, f) -> listOf(f.first, f.last) },
            )
        },
        margin.toULong(),
        object : PackPorts {
            override fun nowMs(): Long = clock()

            override fun freeSpace(dir: String): ULong = File(dir).usableSpace.toULong()

            override fun refusal(engine: String): String? = support.refusal(engine)?.name

            override fun log(line: String) = CoreLog.e(line)
        },
    )

    override fun status(kind: PackKind): PackStatus = shelf.status(kind.id).toKotlin()

    override fun dir(kind: PackKind): File? = shelf.dir(kind.id)?.let(::File)

    override fun verifiedAt(kind: PackKind): Long? = shelf.verifiedAt(kind.id)

    override fun due(kind: PackKind): VerifyDue = when (shelf.due(kind.id)) {
        RsVerifyDue.NONE -> VerifyDue.NONE
        RsVerifyDue.UNVERIFIED -> VerifyDue.UNVERIFIED
        RsVerifyDue.STALE -> VerifyDue.STALE
    }

    // the same monitor as PackShelf's, which PackStore's tidy at the start takes around an import
    @Synchronized
    override fun load(tidy: Boolean) = shelf.load(tidy)

    @Synchronized
    override fun tidy() = shelf.tidy()

    @Synchronized
    override fun sweep() = shelf.sweep()

    // on a background thread: a panic (uniffi's InternalException, a kotlin.Exception) must not end the app, nor say the pack is damaged
    override fun verify(kind: PackKind): Boolean = try {
        shelf.verify(kind.id)
    } catch (@Suppress("TooGenericExceptionCaught", "SwallowedException") e: Exception) {
        CoreLog.e("packs: the check of ${kind.id} failed: $e")
        false
    }

    override fun replacing(manifest: PackManifest): Replacing? =
        shelf.replacing(manifest.toRs())?.let { Replacing(it.installed.toKotlin(), it.crossEngine, it.older) }

    // anything thrown (a panic or a progress callback that threw: uniffi's InternalException) is Unreadable, as PackShelf says it
    @Synchronized
    override fun import(input: InputStream, progress: (copied: Long, total: Long) -> Unit): ImportResult = try {
        when (val r = shelf.import(Input(input), object : PackProgress {
            override fun progress(done: ULong, total: ULong) = progress(done.toLong(), total.toLong())
        })) {
            is RsImportResult.Imported -> ImportResult.Imported(r.manifest.toKotlin(), r.replaced?.toKotlin())
            is RsImportResult.AlreadyThere -> ImportResult.AlreadyThere(r.manifest.toKotlin())
            is RsImportResult.Refused -> ImportResult.Refused(r.why.toKotlin())
        }
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        ImportResult.Refused(Refusal.Unreadable(e.message ?: e.javaClass.simpleName))
    }

    override fun installed(kind: PackKind): PackManifest? = shelf.installed(kind.id)?.toKotlin()

    override fun manifestOf(input: InputStream): PackManifest? = try {
        shelf.manifestOf(Input(input))?.toKotlin()
    } catch (@Suppress("TooGenericExceptionCaught", "SwallowedException") e: Exception) {
        CoreLog.e("packs: a manifest not read: $e")
        null
    }

    private fun RsPackStatus.toKotlin(): PackStatus = when (this) {
        RsPackStatus.Missing -> PackStatus.Missing
        is RsPackStatus.Ready -> PackStatus.Ready(manifest.toKotlin())
        is RsPackStatus.NeedsUpdate -> manifest.toKotlin().let { PackStatus.NeedsUpdate(it, requirements.getValue(it.kind)) }
        is RsPackStatus.NeedsNewerApp -> manifest.toKotlin().let { PackStatus.NeedsNewerApp(it, requirements.getValue(it.kind)) }
        is RsPackStatus.Damaged -> PackStatus.Damaged(manifest.toKotlin())
    }

    private fun RsRefusal.toKotlin(): Refusal = when (this) {
        is RsRefusal.NotAPack -> Refusal.NotAPack(detail)
        is RsRefusal.BadSignature -> Refusal.BadSignature(key)
        is RsRefusal.BadFile -> Refusal.BadFile(path)
        is RsRefusal.Incompatible -> manifest.toKotlin().let { Refusal.Incompatible(it, requirements.getValue(it.kind)) }
        is RsRefusal.NoSpace -> Refusal.NoSpace(need.toLong(), free.toLong())
        is RsRefusal.Unreadable -> Refusal.Unreadable(detail)
        is RsRefusal.Unsupported -> Refusal.Unsupported(manifest.toKotlin(), Refusal.Unsupported.Reason.valueOf(reason))
    }

    companion object {
        /** Why a phone lacking [cpuMissing] (fa.h's FA_CPU_* bits, null: the library does not load) with [memory] bytes cannot run [engine]. */
        fun engineRefusal(engine: String, cpuMissing: Int?, memory: Long): Refusal.Unsupported.Reason? =
            packEngineRefusal(engine, cpuMissing?.toUInt(), memory.toULong())?.let(Refusal.Unsupported.Reason::valueOf)
    }

    // a failing stream (an IOException, or a provider's SecurityException) said as Unreadable, as PackShelf says it
    private class Input(private val input: InputStream) : PackInput {
        override fun read(max: UInt): RsChunk = try {
            val buffer = ByteArray(max.toInt())
            val n = input.read(buffer)
            RsChunk(if (n <= 0) ByteArray(0) else buffer.copyOf(n), null)
        } catch (e: IOException) {
            RsChunk(ByteArray(0), e.message ?: e.javaClass.simpleName)
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            RsChunk(ByteArray(0), e.message ?: e.javaClass.simpleName)
        }
    }
}

private fun RsPackManifest.toKotlin() = PackManifest(
    PackKind.byId(kind) ?: error("no pack $kind"), version, format,
    files.map { PackManifest.Entry(it.path, it.size.toLong(), it.sha256) }, key, engine,
)

internal fun PackManifest.toRs() = RsPackManifest(
    kind.id, version, format, files.map { RsPackEntry(it.path, it.size.toULong(), it.sha256) }, key, engine,
)
