//! The tracking parameters taken off a copied link where ClearURLs' rules may not go (LGPL-3.0, so not the App Store): a
//! short table of our own, written from the sites' own links, read by the same cleaner.

use crate::clear_urls::{ClearUrls, is_url};
use std::sync::OnceLock;

const RULES: &str = include_str!("trackers.json");

// compiled on the first link copied: a keyboard's process may see none
static CLEANER: OnceLock<Option<ClearUrls>> = OnceLock::new();

/// [text] with its link cleaned where it starts with one; else as it is.
pub fn clean(text: String) -> String {
    if !is_url(&text) {
        return text;
    }
    match CLEANER.get_or_init(|| ClearUrls::new(RULES).ok()) {
        Some(c) => c.transform(&text),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("TB-13")
    #[test]
    fn a_links_trackers_go_and_what_it_needs_stays() {
        for (copied, kept) in [
            ("https://example.com/a?id=1&utm_source=x&fbclid=y#top", "https://example.com/a?id=1#top"),
            ("https://example.com/a?utm_source=x", "https://example.com/a"),
            (
                "https://www.bilibili.com/video/BV1x?p=2&vd_source=a&share_source=copy",
                "https://www.bilibili.com/video/BV1x?p=2",
            ),
            ("https://item.taobao.com/item.htm?id=7&spm=a.b&skuId=3", "https://item.taobao.com/item.htm?id=7&skuId=3"),
            (
                "https://mp.weixin.qq.com/s?__biz=a&mid=1&idx=1&sn=b&chksm=c&scene=1",
                "https://mp.weixin.qq.com/s?__biz=a&mid=1&idx=1&sn=b",
            ),
            (
                "https://www.bilibili.com:443/video/BV1x?p=2&vd_source=a&timestamp=1",
                "https://www.bilibili.com:443/video/BV1x?p=2",
            ),
            ("https://x.com:443/a/status/1?s=20", "https://x.com:443/a/status/1"),
            ("https://youtu.be/abc?si=x&t=30", "https://youtu.be/abc?t=30"),
            ("https://x.com/a/status/1?s=20&t=x", "https://x.com/a/status/1"),
            ("https://www.google.com/search?q=a+b&ved=x&ei=y", "https://www.google.com/search?q=a+b"),
            ("https://a.com/?utm_medium=x，看这个", "https://a.com/，看这个"),
        ] {
            assert_eq!(clean(copied.into()), kept);
        }
    }

    // @Uat("TB-13")
    #[test]
    fn nothing_else_is_touched() {
        for text in [
            "看 https://example.com/?utm_source=x",
            "utm_source=x",
            "https://example.com/a?s=20&t=x&si=1&spm=2&from=3&scene=4",
            // a lookalike is not the site
            "https://notbilibili.com/a?vd_source=1",
            "https://example.com/?u=https://www.bilibili.com/&vd_source=1",
            // a site's own parameter where it is not only for tracking: an account's page of articles, a page that is no video
            "https://mp.weixin.qq.com/mp/profile_ext?action=home&__biz=a&scene=124#wechat_redirect",
            "https://space.bilibili.com/1/video?up_id=1&timestamp=2",
            // needed to open the note
            "https://www.xiaohongshu.com/explore/1?xsec_token=a&xsec_source=pc_share",
        ] {
            assert_eq!(clean(text.into()), text);
        }
        assert!(CLEANER.get().is_some_and(Option::is_some), "the table reads");
    }
}
