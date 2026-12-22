/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * PRIVACY.md names the very permissions the builds ask for, in Chinese and in English alike
 * ([AndroidAppConventionPlugin.PermissionCheckTask] holds the builds to its lists).
 */
class PrivacyPolicyTest {

    private val repo = File("../..")
    private val policy = repo.resolve("PRIVACY.md").readLines()

    /** The permissions named under each [heading], up to the next one. */
    private fun named(vararg heading: String): List<List<String>> = policy.indices.filter { policy[it] in heading }.map { at ->
        policy.drop(at + 1).takeWhile { !it.startsWith("#") }.flatMap { PERMISSION.findAll(it).map(MatchResult::value) }.sorted()
    }

    private fun assertNamedInBothLanguages(asked: Collection<String>, vararg heading: String) =
        assertEquals(List(2) { asked.sorted() }, named(*heading))

    @Test
    fun androidsPermissionsAreTheOnesThePolicyNames() =
        assertNamedInBothLanguages(AndroidAppConventionPlugin.PermissionCheckTask.ALLOWED, "### Android")

    @Test
    fun googlePlaysFurtherPermissionsAreTheOnesThePolicyNames() =
        assertNamedInBothLanguages(AndroidAppConventionPlugin.PermissionCheckTask.PLAY_ALLOWED, "#### Google Play 版", "#### From Google Play")

    @Test
    fun harmonyOSsPermissionsAreTheOnesThePolicyNames() {
        val asked = repo.resolve("harmony/entry/src/main/module.json5").readLines().filterNot { it.trimStart().startsWith("//") }
            .flatMap { PERMISSION.findAll(it).map(MatchResult::value) }
        assertTrue(asked.isNotEmpty())
        assertNamedInBothLanguages(asked, "### 鸿蒙（HarmonyOS）", "### HarmonyOS")
    }

    private companion object {
        val PERMISSION = Regex("""(android|ohos)\.permission\.[A-Z_]+""")
    }
}
