/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import java.security.MessageDigest

/**
 * The two resource packs the APK does not carry; each owns asset paths, the same as the APK had them. Without the text pack the keyboard does not work.
 * [engine]: a manifest's engine when it names none, as packs before engines named none.
 */
enum class PackKind(val id: String, val engine: String, private val owned: List<String>) {
    TEXT(
        "text",
        "text",
        listOf(
            "engine/pinyin.data", "engine/english.data", "engine/sentence-model", "engine/stroke.data",
            "engine/table/", "handwriting/",
        ),
    ),
    VOICE("voice", "xasr", listOf("voice/")),
    ;

    fun owns(path: String): Boolean = owned.any { path.startsWith(it) }

    companion object {
        /** Null: the APK's own. */
        fun of(path: String): PackKind? = entries.firstOrNull { it.owns(path) }

        fun byId(id: String): PackKind? = entries.firstOrNull { it.id == id }
    }
}

/**
 * [formats]: a pack of another is not read; [minVersion]: the oldest accepted of each engine this build runs, versions
 * compared within an engine only; [engineFormats]: an engine's own formats within [formats], so one engine's next
 * format is not taken as the other's. Packs are versioned apart from the app.
 */
data class PackRequirement(val formats: IntRange, val minVersion: Map<String, Int>, val engineFormats: Map<String, IntRange> = emptyMap()) {

    fun formatsOf(engine: String): IntRange = engineFormats[engine] ?: formats

    /** Of a newer format, or an engine this build does not know: the app needs updating, not the pack. */
    fun needsNewerApp(manifest: PackManifest): Boolean = manifest.engine !in minVersion || manifest.format > formatsOf(manifest.engine).last

    /** The oldest version of [manifest]'s engine taken; only asked of an engine this build knows. */
    fun oldest(manifest: PackManifest): Int = minVersion.getValue(manifest.engine)
}

/**
 * A pack's `manifest.json`, its zip's first entry, signed by `manifest.sig` (Ed25519, the second). Every file is
 * checked against it as copied, so the signature covers them all.
 *
 * ```
 * {"pack": "text", "version": 1, "format": 1, "key": "f780…",
 *  "files": [{"path": "engine/pinyin.data", "size": 163987720, "sha256": "…"}, …]}
 * ```
 * `key`: the signing key's SHA-256's first 16 hex digits, to say a pack was signed for another build. `engine`
 * (optional): what runs its files, as two packs can fill one slot (voice: `xasr` or `fun`).
 */
class PackManifest(
    val kind: PackKind,
    val version: Int,
    val format: Int,
    val files: List<Entry>,
    val key: String = "",
    val engine: String = kind.engine,
) {
    class Entry(val path: String, val size: Long, val sha256: String)

    val size: Long get() = files.sumOf { it.size }

    /** `format<TAB>n\n` then `path<TAB>size<TAB>sha256\n` by path, SHA-256'd; AssetPacksPlugin's `contentSha256` must match (tests hold both). */
    val contentSha256: String by lazy {
        val digest = MessageDigest.getInstance("SHA-256")
        digest.update("format\t$format\n".toByteArray(Charsets.UTF_8))
        files.sortedBy { it.path }.forEach { digest.update("${it.path}\t${it.size}\t${it.sha256}\n".toByteArray(Charsets.UTF_8)) }
        hex(digest.digest())
    }

    fun sameAs(other: PackManifest) =
        kind == other.kind && engine == other.engine && version == other.version && format == other.format &&
            contentSha256 == other.contentSha256

    companion object {
        const val NAME = "manifest.json"

        // far more than two packs' few dozen files need
        const val MAX_BYTES = 1 shl 20

        fun hex(bytes: ByteArray): String = bytes.joinToString("") { "%02x".format(it.toInt() and 0xff) }
    }
}
