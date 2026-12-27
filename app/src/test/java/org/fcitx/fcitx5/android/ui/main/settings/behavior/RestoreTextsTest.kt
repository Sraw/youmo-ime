/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupHow
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupKind
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLacks
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPreview
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupRestore
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupSkip
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupSkipReason
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupWhy
import org.fcitx.fcitx5.android.uat.withoutLibrary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN")
class RestoreTextsTest {

    private val ctx get() = FcitxApplication.getInstance()

    // an iPhone's just installed: no phrases told of
    @Test
    fun anotherPlatformsConfirmationNamesOnlyWhatItHas() {
        val restore = listOf(BackupRestore(BackupKind.SETTINGS, 100, BackupHow.MERGE), BackupRestore(BackupKind.INPUT_METHODS, 1, BackupHow.MERGE))
        val text = RestoreTexts.confirm(ctx, BackupPreview("ios", "0.7.2", 0, false, restore, emptyList()))
        assertTrue(text, text.startsWith("这是iPhone上的幽默输入法 0.7.2 在") && "做的备份。会换成备份里的：设置。与手机上现有的合并：输入法列表。恢复前的样子留 7 天" in text)
    }

    @Test
    fun theAuxCodeTableIsReplacedByName() {
        val restore = listOf(BackupRestore(BackupKind.AUX_CODE, 1, BackupHow.REPLACE))
        val text = RestoreTexts.confirm(ctx, BackupPreview("ios", "0.7.3", 0, false, restore, emptyList()))
        assertTrue(text, "会换成备份里的：辅助码码表。" in text)
    }

    @Test
    fun whatIsSkippedIsToldByNameNeverByContent() = assertEquals(
        "自定义短语：读不出来或不完整，没有恢复\n2 项设置：要更新的版本才认识 (a_key, b_key)",
        RestoreTexts.skipped(
            ctx,
            listOf(
                BackupSkip(BackupKind.CUSTOM_PHRASE, BackupSkipReason.BAD_ITEM, 1, emptyList()),
                BackupSkip(BackupKind.SETTINGS, BackupSkipReason.UNKNOWN_SETTING, 2, listOf("a_key", "b_key")),
            ),
        ),
    )

    @Test
    fun theLayoutsLeftOutComeFirstByName() = assertRows(
        "none" to { assertEquals("", RestoreTexts.layoutsLeft(ctx, emptyList())) },
        "two" to { assertEquals("没有恢复的布局：我的、k18\n", RestoreTexts.layoutsLeft(ctx, listOf("我的", "k18"))) },
        "without the engine" to {
            withoutLibrary { assertEquals("输入引擎没能加载，这里现在用不了\n没有恢复的布局：k18\n", RestoreTexts.layoutsLeft(ctx, listOf("k18"))) }
        },
    )

    // a theme setting's theme is told of itself
    @Test
    fun aSettingTheBackupCouldNotTakeIsTold() = assertEquals(
        "恢复到 iPhone 或鸿蒙手机时没有这项设置：长按字符（取值太长或认不出）\n" +
            "恢复到 iPhone 或鸿蒙手机时没有这项设置：滑动列（取值太长或认不出）",
        RestoreTexts.lacks(
            ctx,
            listOf(
                BackupLacks(BackupKind.SETTINGS, BackupWhy.BAD_VALUE, "key_lists"),
                BackupLacks(BackupKind.SETTINGS, BackupWhy.BAD_VALUE, "scroll_lists"),
                BackupLacks(BackupKind.SETTINGS, BackupWhy.THEME_MISSING, "dark_mode_theme"),
            ),
        ),
    )

    // the learning is not in the file; what else is too large is, for a restore to skip
    @Test
    fun whatIsTooLargeIsToldAsLeftOutOrSkipped() = assertEquals(
        "学到的词 (learning.fxlb)：太大，没有备份\n自定义短语 (custom-phrases.txt)：这一项太大，恢复时会跳过",
        RestoreTexts.lacks(
            ctx,
            listOf(
                BackupLacks(BackupKind.LEARNING, BackupWhy.TOO_BIG, "words/learning.fxlb"),
                BackupLacks(BackupKind.CUSTOM_PHRASE, BackupWhy.TOO_BIG, "words/custom-phrases.txt"),
            ),
        ),
    )

    @Test
    fun aFailureIsToldInItsOwnWords() = assertRows(
        "the .youmobackup reader's limit, not the old zip's 100,000" to {
            assertEquals("备份里的条目超过 5 万个，不是本应用的备份", RestoreTexts.failed(ctx, BackupFailure.TooManyEntries()))
        },
        "no message: the generic one, no stack in a dialog" to {
            assertEquals("没读成，再试一次。什么都没有恢复", RestoreTexts.failed(ctx, IllegalStateException()))
        },
    )
}
