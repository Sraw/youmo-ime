/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.table

/** A table's roots (字根) per letter key: its [names] and [all] of them. [inPreedit]: the code shows as roots too (仓颉's one root a key); 五笔's keys hold many, so its code stays letters. */
class TableRoots(val names: Map<Char, String>, val all: Map<Char, List<String>>, val inPreedit: Boolean) {

    /** [code] in roots, one character per letter (so the cursor counts the same), the rest as typed. */
    fun spell(code: String): String {
        if (!inPreedit) return code
        val out = StringBuilder(code.length)
        for (c in code) out.append(names[c]?.singleOrNull() ?: c)
        return out.toString()
    }

    companion object {
        val CANGJIE: TableRoots = roots(
            "a日 b月 c金 d木 e水 f火 g土 h竹 i戈 j十 k大 l中 m一 n弓 o人 p心 q手 r口 s尸 t廿 u山 v女 w田 x難 y卜 z重",
        ).let { names -> TableRoots(names, names.mapValues { listOf(it.value) }, inPreedit = true) }

        /** 王码五笔 86's 键名 and roots per key (zh.wikipedia 86版五笔字根, izywang.com/126.html); only roots that are characters, 礻 and 衤 without their dots as the 口诀 says. Z has none: the 学习键. */
        val WUBI86: TableRoots = TableRoots(
            roots("g王 f土 d大 s木 a工 h目 j日 k口 l田 m山 t禾 r白 e月 w人 q金 y言 u立 i水 o火 p之 n已 b子 v女 c又 x纟"),
            mapOf(
                'g' to "王 龶 戋 五 一",
                'f' to "土 士 二 干 十 寸 雨",
                'd' to "大 犬 三 古 石 厂 丆 ナ 镸",
                's' to "木 丁 西 覀",
                'a' to "工 戈 艹 廾 廿 匚 七 弋",
                'h' to "目 上 止 卜 ⺊ 虍 丨",
                'j' to "日 曰 早 刂 虫",
                'k' to "口 川",
                'l' to "田 甲 囗 四 罒 皿 车 力",
                'm' to "山 由 贝 冂 几",
                't' to "禾 竹 ⺮ 丿 彳 攵 夂",
                'r' to "白 手 扌 龵 斤",
                'e' to "月 彡 乃 用 豕 爫",
                'w' to "人 亻 八 癶",
                'q' to "金 钅 勹 ⺈ 乂 儿 夕",
                'y' to "言 讠 文 方 广 亠 丶",
                'u' to "立 辛 六 门 疒 丬 冫 丷",
                'i' to "水 氵 氺 小 ⺌",
                'o' to "火 灬 米",
                'p' to "之 辶 廴 冖 宀 礻 衤",
                'n' to "已 巳 己 尸 心 忄 羽 乙",
                'b' to "子 孑 耳 了 也 卩 阝 凵",
                'v' to "女 刀 九 臼 彐 巛",
                'c' to "又 巴 马 厶",
                'x' to "纟 弓 匕 幺",
            ).mapValues { it.value.split(' ') },
            inPreedit = false,
        )

        /**
         * 98 五笔's 键名 and 码元 per key, as 98wubi-tables' 字根图 (透明码元图) draws them; only those that are characters, and
         * of those only ones the table codes under their key (豕 is gei, 牛 tgk: drawn without a stroke).
         */
        val WUBI98: TableRoots = TableRoots(
            roots("g王 f土 d大 s木 a工 h目 j日 k口 l田 m山 t禾 r白 e月 w人 q金 y言 u立 i水 o火 p之 n已 b子 v女 c又 x幺"),
            mapOf(
                'g' to "王 一 五 夫 龶",
                'f' to "土 士 干 二 十 寸 甘 雨 未",
                'd' to "大 犬 戊 三 古 石 厂 丆 ナ 镸",
                's' to "木 丁 西 覀",
                'a' to "工 匚 戈 弋 七 艹 廾 廿",
                'h' to "目 丨 上 卜 ⺊ 止 虍",
                'j' to "日 曰 早 刂 虫",
                'k' to "口 川",
                'l' to "田 甲 囗 四 罒 皿 车",
                'm' to "山 由 贝 冂",
                't' to "禾 丿 竹 ⺮ 彳 攵 夂",
                'r' to "白 斤 丘 气 乂 手 扌 龵",
                'e' to "月 彡 用 力 豸 毛 臼 爫",
                'w' to "人 亻 八 几 癶",
                'q' to "金 钅 勹 夕 ⺈ 鸟 儿 犭",
                'y' to "言 讠 丶 文 方 亠",
                'u' to "立 辛 六 门 疒 丬 冫 丷 羊 䒑",
                'i' to "水 氵 氺 小 ⺌",
                'o' to "火 灬 业 广 米",
                'p' to "之 辶 廴 冖 宀 礻 衤",
                'n' to "已 巳 己 乙 尸 心 忄 羽",
                'b' to "子 孑 了 耳 卩 阝 也 乃 凵 皮",
                'v' to "女 刀 九 艮 彐 巛",
                'c' to "又 厶 巴 马",
                'x' to "幺 弓 匕 母",
            ).mapValues { it.value.split(' ') },
            inPreedit = false,
        )

        private fun roots(pairs: String): Map<Char, String> = pairs.split(' ').associate { it[0] to it.substring(1) }
    }
}

enum class KeyLabels(val key: String) {
    NONE("None"),
    NAMES("Names"),
    ROOTS("Roots"),
    ;

    companion object {
        fun of(key: String): KeyLabels? = entries.firstOrNull { it.key == key }
    }
}
