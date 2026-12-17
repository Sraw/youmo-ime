/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import java.io.ByteArrayOutputStream
import java.nio.charset.Charset
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.Signature
import java.util.zip.CRC32
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** One format, the slot's own engine. */
fun packRequirement(kind: PackKind, format: Int, minVersion: Int) = PackRequirement(format..format, mapOf(kind.engine to minVersion))

/** Signed packs made as the build makes them (PackTask), with a test key through the JDK's Ed25519. */
class TestPacks(val keys: KeyPair = KeyPairGenerator.getInstance("Ed25519").generateKeyPair()) {

    /** The raw 32-byte public key: the X.509 encoding's last 32 bytes. */
    val publicKey: ByteArray = keys.public.encoded.let { it.copyOfRange(it.size - KEY_SIZE, it.size) }

    fun sign(message: ByteArray): ByteArray = Signature.getInstance("Ed25519").run {
        initSign(keys.private)
        update(message)
        sign()
    }

    /** The manifest's JSON for [files] (path to bytes), as the build writes it; [sha] overrides a file's SHA-256; [engine] null: none named. */
    fun manifest(
        kind: PackKind,
        files: Map<String, ByteArray>,
        version: Int = 1,
        format: Int = 1,
        sha: Map<String, String> = emptyMap(),
        engine: String? = null,
    ): ByteArray {
        val entries = files.entries.joinToString(",") { (path, bytes) ->
            val quoted = path.replace("\\", "\\\\").replace("\"", "\\\"")
            """{"path": "$quoted", "size": ${bytes.size}, "sha256": "${sha[path] ?: sha256(bytes)}"}"""
        }
        // the signing key's SHA-256, its first 16 hex digits
        val key = sha256(publicKey).take(16)
        val named = engine?.let { """"engine": "$it", """ }.orEmpty()
        return """{"pack": "${kind.id}", "version": $version, "format": $format, $named"key": "$key", "files": [$entries]}""".toByteArray()
    }

    /** A pack's bytes: [manifest], its signature, then [entries], names in [charset] (ISO 8859-1 writes byte 0xFF as is). */
    fun pack(
        kind: PackKind,
        files: Map<String, ByteArray>,
        version: Int = 1,
        format: Int = 1,
        manifest: ByteArray = manifest(kind, files, version, format),
        signature: ByteArray = sign(manifest),
        entries: Map<String, ByteArray> = files,
        charset: Charset = Charsets.UTF_8,
    ): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out, charset).use { zip ->
            stored(zip, PackManifest.NAME, manifest)
            stored(zip, "manifest.sig", signature)
            entries.forEach { (path, bytes) -> stored(zip, path, bytes) }
        }
        return out.toByteArray()
    }

    companion object {
        private const val KEY_SIZE = 32

        fun sha256(bytes: ByteArray): String = PackManifest.hex(MessageDigest.getInstance("SHA-256").digest(bytes))

        fun stored(zip: ZipOutputStream, name: String, bytes: ByteArray) {
            val entry = ZipEntry(name)
            entry.method = ZipEntry.STORED
            entry.size = bytes.size.toLong()
            entry.compressedSize = bytes.size.toLong()
            entry.crc = CRC32().apply { update(bytes) }.value
            zip.putNextEntry(entry)
            zip.write(bytes)
            zip.closeEntry()
        }

        /** A text pack's files, small: what a test needs of one is that it is there. */
        val TEXT_FILES = mapOf(
            "engine/pinyin.data" to ByteArray(1000) { it.toByte() },
            "engine/table/wbx.data" to "wubi".toByteArray(),
            "handwriting/chars.txt" to "一二三".toByteArray(),
        )

        val VOICE_FILES = mapOf(
            "voice/encoder.ort" to ByteArray(3000) { (it * 7).toByte() },
            "voice/tokens.txt" to "a 1\n".toByteArray(),
        )
    }
}
