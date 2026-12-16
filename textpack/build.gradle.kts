/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
import java.util.Base64
import java.util.zip.ZipFile

// Google Play's text pack: the signed .youmopack as it is, a fast-follow asset pack of the play build's AAB only
// (an APK takes no asset pack). Play downloads it after the install; the app imports it, then removes it (app/src/play).
plugins {
    id("com.android.asset-pack")
}

assetPack {
    packName = "textpack"
    dynamicDelivery {
        deliveryType = "fast-follow"
    }
}

// AGP reads an asset pack from src/main/assets alone (no generated source): the pack is synced in, untracked (.gitignore)
val syncTextPack = tasks.register<Sync>("syncTextPack") {
    dependsOn(":app:packTextPack")
    from(rootProject.layout.projectDirectory.dir("app/build/packs")) {
        include("youmo-text-v*.youmopack")
        rename { "youmo-text.youmopack" }
    }
    into(layout.projectDirectory.dir("src/main/assets"))
    val releaseKeys = rootProject.file("app/pack-keys/release.pub")
    inputs.file(releaseKeys)
    // a play build trusts the release key alone: a pack signed with the test key would sit unusable on every phone
    doLast {
        val packs = destinationDir.listFiles().orEmpty().filter { it.isFile }
        check(packs.size == 1) { "one text pack expected in $destinationDir, found ${packs.map { it.name }}" }
        val key = ZipFile(packs.single()).use { zip -> zip.getInputStream(zip.getEntry("manifest.json")).reader().readText() }
            .let { Regex("\"key\"\\s*:\\s*\"([0-9a-f]+)\"").find(it)?.groupValues?.get(1) }
        val released = releaseKeys.readLines().map { it.trim() }.filter { it.isNotEmpty() && !it.startsWith("#") }.map { line ->
            val raw = Base64.getDecoder().decode(line)
            java.security.MessageDigest.getInstance("SHA-256").digest(raw).joinToString("") { "%02x".format(it) }.take(16)
        }
        check(key in released) { "the text pack is signed with key $key, not the release key ($released): set youmo.packKey in local.properties" }
    }
}
