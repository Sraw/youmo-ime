/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */

import org.gradle.api.JavaVersion

object Versions {

    val java = JavaVersion.VERSION_21
    const val compileSdk = 36
    const val minSdk = 29
    const val targetSdk = 36

    // the translations the app ships, English being the source (the app's localeFilters)
    val translations = listOf("zh_CN", "zh_TW")

    const val defaultCMake = "3.31.6"
    const val defaultNDK = "30.0.16248370"
    const val defaultBuildTools = "36.1.0"

    // NOTE: raise this for a release; the version code follows it (versionCodeOf)
    const val baseVersionName = "0.8.0"
    val baseVersionCode = versionCodeOf(baseVersionName)

    private val abiIds = mapOf("armeabi-v7a" to 1, "arm64-v8a" to 2, "x86" to 3, "x86_64" to 4)
    val supportedABIs = abiIds.keys
    const val fallbackABI = "arm64-v8a"

    // built without -PbuildABI: the released ABI alone; the emulator tasks pass theirs
    val defaultABIs = setOf(fallbackABI)

    /** The ABIs a build makes: [override] (-PbuildABI / BUILD_ABI, comma-separated) if given, else [defaultABIs]. */
    fun buildABIs(override: String?): Collection<String> = override?.split(",") ?: defaultABIs

    fun calculateVersionCode(abi: String = fallbackABI): Int {
        val abiId = abiIds[abi] ?: 0
        return baseVersionCode * 10 + abiId
    }

    /** Google Play's, which takes no code twice: [bump] up from [calculateVersionCode] for each re-upload of this version. */
    fun playVersionCode(bump: Int): Int {
        val code = calculateVersionCode() + bump
        require(bump >= 1 && code / 10 == baseVersionCode) {
            "youmo.playVersionCodeBump $bump: 1 to ${9 - calculateVersionCode() % 10}, or the code is an earlier upload's or the next version's"
        }
        return code
    }

    /** The version code of the release [name], major.minor.patch: 12 at 0.1.0, +1 a patch, +100 a minor, +10,000 a major. */
    internal fun versionCodeOf(name: String): Int {
        // minor and patch below 100: 0.1.100 would have 0.2.0's code
        val (major, minor, patch) = requireNotNull(Regex("(\\d+)\\.(\\d{1,2})\\.(\\d{1,2})").matchEntire(name)) {
            "version name $name: not major.minor.patch with minor and patch below 100"
        }.destructured.toList().map(String::toInt)
        val code = 12 + major * 10_000 + (minor - 1) * 100 + patch
        require(code >= 12) { "version name $name: before 0.1.0, the first release" }
        return code
    }

    /** [versionName] checked: a release's, built at its tag, must be [baseVersionName], or it would carry the last one's code. */
    fun checkedVersionName(versionName: String, base: String = baseVersionName): String {
        // a pre-release at its tag is that version's too: its number before the dash
        val release = RELEASE_NAME.matchEntire(versionName)?.value ?: PRE_RELEASE_NAME.matchEntire(versionName)?.groupValues?.get(1)
        check(release == null || release == base) {
            "built at v$versionName with baseVersionName $base: raise baseVersionName in Versions.kt (baseVersionCode follows it)"
        }
        return versionName
    }

    /** Whether [versionName] is a release's or a pre-release's, built at its tag (what releaseBundles ships). */
    fun isTaggedName(versionName: String) = RELEASE_NAME.matches(versionName) || PRE_RELEASE_NAME.matches(versionName)

    // a release's name at its tag: 0.1.0, not 0.1.0-5-gabc1234 past it nor 0.1.0-untagged
    private val RELEASE_NAME = Regex("\\d+(\\.\\d+)*")

    // a pre-release's at its tag: 0.6.0-beta1, 0.6.0-rc.2; not 0.6.0-beta1-3-gabc1234 past it nor 0.6.0-untagged
    private val PRE_RELEASE_NAME = Regex("(\\d+(?:\\.\\d+)*)-(?!untagged$)[A-Za-z][0-9A-Za-z.]*")
}
