/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GuidePackPageTest {

    private fun pack(kind: PackKind = PackKind.TEXT, version: Int = 1, sha: Char = '0') =
        PackManifest(kind, version, 1, listOf(PackManifest.Entry("${kind.id}/a", 1, sha.toString().repeat(64))))

    private val v1 = pack()
    private val ready = PackStatus.Ready(v1)

    @Test
    fun theSkipNoteGoesOnlyWithAUsableTextPack() = assertRows(
        "none" to { assertTrue(GuidePackPage.warns(PackStatus.Missing)) },
        "imported" to { assertFalse(GuidePackPage.warns(ready)) },
        "too old for this app" to { assertTrue(GuidePackPage.warns(PackStatus.NeedsUpdate(v1, PackRequirement.of(PackKind.TEXT, 1, 2)))) },
        "damaged" to { assertTrue(GuidePackPage.warns(PackStatus.Damaged(v1))) },
    )

    @Test
    fun theTextPackJustImportedIsSaidByTheStatusLineAlone() = assertRows(
        "first import" to { assertTrue(GuidePackPage.restates(ImportResult.Imported(v1, null), ready)) },
        "over an older one" to { assertTrue(GuidePackPage.restates(ImportResult.Imported(pack(version = 2), pack()), PackStatus.Ready(pack(version = 2)))) },
        "over a newer one, said" to { assertFalse(GuidePackPage.restates(ImportResult.Imported(v1, pack(version = 3)), ready)) },
        "kept the newer one, said" to { assertFalse(GuidePackPage.restates(ImportResult.KeptNewer(v1, pack(version = 3)), ready)) },
        "over another engine's, said" to {
            val other = PackManifest(PackKind.TEXT, 1, 1, v1.files, engine = "other")
            assertFalse(GuidePackPage.restates(ImportResult.Imported(v1, other), ready))
        },
        "the same again, said" to { assertFalse(GuidePackPage.restates(ImportResult.AlreadyThere(v1), ready)) },
        "refused, said" to { assertFalse(GuidePackPage.restates(ImportResult.Refused(Refusal.BadFile("a")), ready)) },
        "the voice pack, said" to {
            assertFalse(GuidePackPage.restates(ImportResult.Imported(pack(PackKind.VOICE), null), ready))
        },
        "not the one in use, said" to { assertFalse(GuidePackPage.restates(ImportResult.Imported(pack(sha = '1'), null), ready)) },
        "unusable, said" to { assertFalse(GuidePackPage.restates(ImportResult.Imported(v1, null), PackStatus.Damaged(v1))) },
    )
}
