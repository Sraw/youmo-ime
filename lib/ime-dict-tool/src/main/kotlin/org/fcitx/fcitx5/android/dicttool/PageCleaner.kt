/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import java.util.BitSet

/** CommonCrawl's pages less what FineWeb's filters would drop; lines counted in a count-min sketch over two passes. */
class PageCleaner(sketchBits: Int = NewWords.SKETCH_BITS, private val minRepeats: Int = MIN_REPEATS) {

    private val seen = NewWords.Sketch(sketchBits)

    fun count(text: String) = lines(text) { seen.add(hash(it)) }

    /** [text] with the lines that stay, or null for a page that does not. */
    fun clean(text: String): String? {
        val own = ArrayList<String>()
        lines(text) { line ->
            val prose = line.any { it in END } || line.count(TextChars::isHan) >= MIN_LINE_HAN
            if (prose && seen.count(hash(line)) < minRepeats) own.add(line)
        }
        // judged with its obscene lines, the strongest word of what it is, and then without them
        val said = own.joinToString("\n")
        // lower-cased once (av and AV are one): an indexOf that ignores case is a generic loop
        val lower = said.lowercase()
        val saidHan = said.count(TextChars::isHan)
        if (spam(lower) * PER_MILLE > saidHan * MAX_SPAM || vices.any { it.sold(lower, saidHan) }) return null
        val page = own.filter { line -> OBSCENE.none { line.occurrences(it) > 0 } }.joinToString("\n")
        var han = 0
        val chars = BitSet()
        for (c in page) {
            if (TextChars.isHan(c)) han++
            chars.set(c.code)
        }
        return when {
            han < MIN_PAGE_HAN -> null
            chars.cardinality() * MIN_VARIETY < minOf(han, VARIETY_HAN) -> null
            else -> page
        }
    }

    private inline fun lines(text: String, line: (String) -> Unit) {
        for (raw in text.split('\n')) {
            val trimmed = raw.trim()
            if (trimmed.isNotEmpty()) line(trimmed)
        }
    }

    /** How often the spam words occur in [page], or 0 when none of [SELLING] and few of [EVERYDAY] do. */
    private fun spam(page: String): Int {
        var selling = 0
        var everyday = 0
        var total = 0
        for (word in SELLING) {
            val n = page.occurrences(word)
            if (n > 0) selling++
            total += n
        }
        for (spellings in EVERYDAY) {
            val n = spellings.sumOf { page.occurrences(it) }
            if (n > 0) everyday++
            total += n
        }
        return if (selling > 0 || everyday >= MIN_EVERYDAY) total else 0
    }

    /**
     * What a page sells of porn, gambling or drugs, though its words are few among the text: [own] words are such pages'
     * alone, [beside] ones count only with them; each list is one word's spellings. [told]: the police and the courts
     * write of it too, so a page with their words is let through up to [MAX_TOLD].
     */
    private inner class Vice(private val own: List<List<String>>, private val beside: List<List<String>>, private val told: Boolean) {

        fun sold(page: String, han: Int): Boolean {
            val ours = own.map { spellings -> spellings.sumOf { page.occurrences(it) } }.filter { it > 0 }
            if (ours.isEmpty()) return false
            val others = beside.map { spellings -> spellings.sumOf { page.occurrences(it) } }.filter { it > 0 }
            val words = ours.size + others.size
            val rate = (ours.sum() + others.sum()) * PER_MILLE
            val sold = words >= 2 && rate > han || ours.sum() >= REPEATED && rate > han * 2 ||
                // a novel of 50,000 characters says them seldom, and several
                !told && ours.size >= 2 && words >= MIN_NOVEL
            return sold && !(told && rate < han * MAX_TOLD && LAW.count { it in page } >= 2)
        }
    }

    private val vices = listOf(
        Vice(PORN, PORN_BESIDE + PORN_TOLD, told = false), Vice(PORN_TOLD, PORN + PORN_BESIDE, told = true),
        Vice(BETTING, BETTING_BESIDE, told = true), Vice(DRUGS, DRUGS_BESIDE, told = true),
    )

    private fun String.occurrences(word: String): Int {
        var n = 0
        var at = indexOf(word)
        while (at >= 0) {
            if (whole(word, at)) n++
            at = indexOf(word, at + word.length)
        }
        return n
    }

    // a Latin word only whole: not the av of have or Java; nor any inside an everyday word (曹操逼迫)
    private fun String.whole(word: String, at: Int): Boolean {
        val inside = INSIDE[word]
        if (inside != null && (getOrNull(at - 1)?.let { it in inside.before } == true || getOrNull(at + word.length)?.let { it in inside.after } == true)) return false
        val joinedBefore = latin(word.first()) && latin(getOrNull(at - 1))
        val joinedAfter = latin(word.last()) && latin(getOrNull(at + word.length))
        return !joinedBefore && !joinedAfter
    }

    private fun latin(c: Char?) = c != null && (c in 'a'..'z' || c in 'A'..'Z')

    companion object {
        const val MIN_REPEATS = 5
        const val MIN_LINE_HAN = 20
        const val MIN_PAGE_HAN = 200

        /** FNV-1a over the chars. */
        fun hash(line: String): Long {
            var h = FNV_OFFSET
            for (c in line) h = (h xor c.code.toLong()) * FNV_PRIME
            return h
        }

        // no ASCII ';', unlike Examples.ENDS: a line of code or CSS ends in one and is no prose
        private const val END = "。！？!?；…"

        // a word of SELLING says a page sells alone; one of EVERYDAY (亚洲杯, 黄色的花) only beside another
        private val SELLING = listOf(
            "精品国产", "一区二区", "无码", "约炮", "约啪", "国产精品", "人妻", "博彩", "娱乐城", "百家乐", "老虎机", "买球",
        )
        private val EVERYDAY = listOf(
            listOf("久久"), listOf("日韩", "欧美", "亚洲"), listOf("成人"), listOf("色情"), listOf("黄色"), listOf("av"),
            listOf("自拍"), listOf("偷拍"), listOf("在线观看"), listOf("免费观看"), listOf("赌场"), listOf("彩票"),
            listOf("开云"), listOf("真人"), listOf("下注"), listOf("体育app"),
        )
        // a line with one is left out of a page that stays; not 日逼, as in 春节临近、末日逼近
        private val OBSCENE = listOf(
            "操逼", "草逼", "艹逼", "肏", "屄", "鸡巴", "雞巴", "鷄巴", "骚穴", "騷穴", "嫩穴", "淫穴", "骚逼", "騷逼", "淫水", "大屌",
        )

        /** The characters that make a word the part of an everyday one, [before] it (曹 操逼) or [after] it (操逼 近). */
        private class Inside(val before: String, val after: String)

        private const val COUNTED = "日℃度个岁家年名中路号0123456789"
        private val INSIDE = mapOf(
            "操逼" to Inside("曹体情", "近迫真"), "草逼" to Inside("", "近真"), "小穴" to Inside("", "位道"),
            "鸡八" to Inside("", "只块宝个斤两元千百十万种月"), "乳交" to Inside("牛羊母豆水", "易换叉融"), "鸡吧" to Inside("吃买炸烤只", ""), "巨乳" to Inside("", "症"),
            "潮吹" to Inside("海浪热寒", "来拂过响"), "乐竞" to Inside("音娱快", "赛争技猜相"), "乐鱼" to Inside("快音娱可欢", ""),
            "北京28" to Inside("", COUNTED), "加拿大28" to Inside("", COUNTED), "华体会" to Inside("中清才年精", ""),
            "米兰体育" to Inside("", "场馆"), "皇冠体育" to Inside("", "场馆"), "开云官方" to Inside("", "宣"),
            "藤素" to Inside("公黄钩青血", ""),
        )

        // a common word's part is in none of the first lists unless INSIDE tells it apart (内射, as in 国内射击, is not), nor
        // is a name's (韦德, 九游) or news' (博彩)
        private val PORN = listOf(
            listOf("操逼", "草逼", "艹逼"), listOf("肏"), listOf("屄"), listOf("鸡巴", "鸡吧", "雞巴", "鷄巴", "鸡八"),
            listOf("小穴", "骚穴", "騷穴", "嫩穴", "蜜穴", "淫穴", "肉穴"), listOf("骚逼", "騷逼", "骚货", "騷貨"), listOf("乳交"),
            listOf("颜射", "顏射"), listOf("潮吹"), listOf("淫水"), listOf("爆乳", "巨乳"), listOf("大屌"),
            listOf("黑料网", "黑料網", "吃瓜网", "吃瓜網"), listOf("麻豆传媒", "麻豆傳媒"), listOf("av女优", "av女優"),
        )
        // the police's warnings and news of raids say these too
        private val PORN_TOLD = listOf(
            listOf("裸聊"), listOf("约炮", "約炮", "约啪", "約啪"),
            listOf("成人影片", "成人视频", "成人网站", "成人小说", "成人視頻", "成人網站", "成人小說"),
        )
        private val PORN_BESIDE = listOf(
            listOf("自慰"), listOf("抽插"), listOf("淫荡", "淫蕩"), listOf("内射", "內射"), listOf("口爆"), listOf("肉棒"),
            listOf("无套", "無套"), listOf("艳照", "艷照"), listOf("黄片"), listOf("高h"), listOf("肉文"), listOf("里番"),
            listOf("人妻"), listOf("无码", "無碼"), listOf("奶子"), listOf("母狗"),
        )
        private val BETTING = listOf(
            listOf("娱乐城", "娛樂城"), listOf("百家乐", "百家樂"), listOf("老虎机", "老虎機"), listOf("时时彩", "時時彩"),
            listOf("体育投注", "體育投注", "投注平台", "投注平臺", "投注网站"), listOf("真人娱乐", "真人娛樂"), listOf("电子游艺", "電子遊藝"),
            listOf("皇冠体育", "皇冠體育"), listOf("开云体育", "开云官网", "开云官方", "开云入口", "开云online", "云开官网"), listOf("乐鱼"),
            listOf("华体会"), listOf("九游会", "九游体育", "九游官网", "九游娱乐"), listOf("米兰体育", "米兰官方站"), listOf("星空体育"),
            listOf("中欧体育", "中欧官网"), listOf("bob体育"), listOf("hth"), listOf("mk体育"), listOf("ayx"), listOf("三亿体育"), listOf("奇异果体育"),
            listOf("雷竞技"), listOf("乐竞"), listOf("加拿大28", "北京28"),
        )
        private val BETTING_BESIDE = listOf(
            listOf("博彩"), listOf("九游"), listOf("彩金"), listOf("返水"), listOf("首存"), listOf("注册送", "註冊送"), listOf("葡京"),
            listOf("亚博"), listOf("凯发"), listOf("体育官网", "体育平台", "体育app", "娱乐平台", "體育平台", "體育官網"), listOf("爱游戏"), listOf("必威"),
            listOf("真钱"), listOf("韦德"), listOf("买球", "買球"), listOf("官网入口", "官方网站入口", "官网登录", "登录入口", "在线登录"),
        )
        // what is put in a drink and what is sold for the bed; not the names of narcotics, which news and law alone say here
        private val DRUGS = listOf(
            listOf("春药", "春藥", "催情药", "催情藥", "催情水", "催情液"), listOf("迷药", "迷藥", "迷奸药", "迷姦藥", "迷情药", "迷情藥"),
            listOf("听话水", "聽話水", "乖乖水", "失忆水", "失憶水"), listOf("印度神油"), listOf("藤素"),
        )
        private val DRUGS_BESIDE = listOf(
            listOf("催情"), listOf("必利劲", "必利勁"), listOf("威而钢", "威而鋼", "犀利士"), listOf("ghb"), listOf("三唑仑"),
            listOf("持久液", "延时喷剂", "延時噴劑"),
        )
        private val LAW = listOf("警方", "公安", "民警", "法院", "检察", "判处", "嫌疑人", "禁毒", "缉毒", "反诈")
        private const val REPEATED = 3
        private const val MIN_NOVEL = 3
        private const val MAX_TOLD = 10
        private const val PER_MILLE = 1000
        private const val MAX_SPAM = 3
        private const val MIN_EVERYDAY = 2

        // fewer than one different character in ten Han ones, or 200 on a long page: the same few over and over
        private const val MIN_VARIETY = 10
        private const val VARIETY_HAN = 2000
        private const val FNV_OFFSET = -0x340d631b7bdddcdbL
        private const val FNV_PRIME = 0x100000001b3L
    }
}
