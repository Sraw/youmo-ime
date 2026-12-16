/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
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
        val (manifest, signature) = ZipFile(packs.single()).use { zip ->
            fun bytes(name: String) = zip.getEntry(name)?.let { e -> zip.getInputStream(e).use { it.readBytes() } } ?: error("${packs.single()}: no $name")
            bytes("manifest.json") to bytes("manifest.sig")
        }
        val released = AssetPacksPlugin.readKeys(releaseKeys)
        check(released.any { AssetPacksPlugin.verifies(it, manifest, signature) }) {
            "the text pack is not signed with the release key (${released.map(AssetPacksPlugin::keyName)}): set youmo.packKey in local.properties"
        }
    }
}
