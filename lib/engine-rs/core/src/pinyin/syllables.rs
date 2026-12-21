// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use std::collections::HashMap;
use std::sync::OnceLock;

// `Syllables.SPELLINGS`, which is append-only: data files store these ids
const SPELLINGS: &str = "a ai an ang ao ba bai ban bang bao bei ben beng bi bian biang biao bie bin bing bo bong bu \
ca cai can cang cao ce cen ceng cha chai chan chang chao che chen cheng chi chong chou \
chu chua chuai chuan chuang chui chun chuo ci cong cou cu cuan cui cun cuo da dai dan dang \
dao de dei den deng di dia dian diao die din ding diu dong dou du duan dui dun duo e ei en \
eng er fa fan fang fei fen feng fiao fo fou fu ga gai gan gang gao ge gei gen geng gong gou \
gu gua guai guan guang gui gun guo ha hai han hang hao he hei hen heng hong hou hu hua huai \
huan huang hui hun huo ji jia jian jiang jiao jie jin jing jiong jiu ju juan jue jun ka kai \
kan kang kao ke kei ken keng kong kou ku kua kuai kuan kuang kui kun kuo la lai lan lang lao \
le lei leng li lia lian liang liao lie lin ling liu lo long lou lu luan lun luo lv lve m ma \
mai man mang mao me mei men meng mi mian miao mie min ming miu mo mou mu n na nai nan nang \
nao ne nei nen neng ng ni nia nian niang niao nie nin ning niu nong nou nu nuan nun nuo nv \
nve o ou pa pai pan pang pao pei pen peng pi pian piao pie pin ping po pou pu qi qia qian \
qiang qiao qie qin qing qiong qiu qu quan que qun r ran rang rao re ren reng ri rong rou ru \
rua ruan rui run ruo sa sai san sang sao se sen seng sha shai shan shang shao she shei shen \
sheng shi shou shu shua shuai shuan shuang shui shun shuo si song sou su suan sui sun suo ta \
tai tan tang tao te tei teng ti tian tiao tie ting tong tou tu tuan tui tun tuo wa wai wan \
wang wei wen weng wo wong wu xi xia xian xiang xiao xie xin xing xiong xiu xu xuan xue xun \
ya yan yang yao ye yi yin ying yo yong you yu yuan yue yun za zai zan zang zao ze zei zen \
zeng zha zhai zhan zhang zhao zhe zhei zhen zheng zhi zhong zhou zhu zhua zhuai zhuan \
zhuang zhui zhun zhuo zi zong zou zu zuan zui zun zuo \
A B C D E F G H I J K L M N O P Q R S T U V W X Y Z";

/// Every syllable the dictionary may use, by id (`engine/pinyin/Syllables.kt`). `v` is ü; upper case are
/// Latin letters; `r` is 儿; `m`, `n`, `ng` are 呣, 嗯.
pub struct Syllables {
    spellings: Vec<&'static str>,
    ids: HashMap<&'static str, i32>,
}

pub fn syllables() -> &'static Syllables {
    static S: OnceLock<Syllables> = OnceLock::new();
    S.get_or_init(|| {
        let spellings: Vec<&'static str> = SPELLINGS.split(' ').collect();
        let ids = spellings.iter().enumerate().map(|(i, s)| (*s, i as i32)).collect();
        Syllables { spellings, ids }
    })
}

impl Syllables {
    pub fn count(&self) -> usize {
        self.spellings.len()
    }

    /// The id of [spelling], or -1 if it is not a syllable.
    pub fn id(&self, spelling: &str) -> i32 {
        *self.ids.get(spelling).unwrap_or(&-1)
    }

    pub fn spelling(&self, id: i32) -> &'static str {
        self.spellings[id as usize]
    }

    /// CRC32 of the first [count] spellings, space-separated.
    pub fn checksum(&self, count: usize) -> u32 {
        crate::data::crc32(self.spellings[..count].join(" ").as_bytes())
    }

    /// Whether data built with the first [count] syllables, summed to [checksum], uses this table's ids.
    pub fn matches(&self, count: i64, checksum: i64) -> bool {
        (1..=self.count() as i64).contains(&count) && self.checksum(count as usize) as i64 == checksum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_those_the_data_is_compiled_with() {
        let s = syllables();
        assert_eq!(s.count(), 448);
        assert_eq!(s.id("a"), 0);
        assert_eq!(s.id("zuo"), 421);
        assert_eq!(s.id("A"), 422);
        assert_eq!(s.id("x"), -1);
        assert!(s.matches(437, s.checksum(437) as i64));
        assert!(s.matches(422, s.checksum(422) as i64));
        assert!(!s.matches(449, 0));
    }
}
