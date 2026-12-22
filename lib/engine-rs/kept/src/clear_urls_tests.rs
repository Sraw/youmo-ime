//! Android's `ClearURLsTest.kt` case for case: its answers are the oracle.

use super::ClearUrls;
use std::sync::OnceLock;

fn clear_urls() -> &'static ClearUrls {
    static RULES: OnceLock<ClearUrls> = OnceLock::new();
    RULES.get_or_init(|| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/src/main/res/raw/clearurls_rules.json");
        ClearUrls::new(&std::fs::read_to_string(path).unwrap()).unwrap()
    })
}

fn t(text: &str) -> String {
    clear_urls().transform(text)
}

#[test]
fn text_that_is_not_a_url_is_left_alone() {
    let text = "see https://example.com/?utm_source=x";
    assert_eq!(text, t(text));
}

#[test]
fn tracking_parameters_are_removed_and_others_kept() {
    assert_eq!(
        "https://example.com/page?id=42#top",
        t("https://example.com/page?utm_source=news&id=42&fbclid=abc#top")
    );
}

#[test]
fn a_url_left_with_no_parameters_ends_without_question_mark_or_hash() {
    assert_eq!("https://example.com/p", t("https://example.com/p?utm_source=x"));
    assert_eq!("https://example.com/p", t("https://example.com/p?utm_source=x#utm_campaign=y"));
}

// instagram's redirection rule takes the end of `igsh=…U=` and of `menu=1` for a link wrapped in this one
// @Uat("TB-13")
#[test]
fn what_a_redirection_names_is_taken_only_where_it_is_a_link() {
    assert_eq!(
        "https://www.instagram.com/reel/C8abc/",
        t("https://www.instagram.com/reel/C8abc/?igsh=MWFiY2RlZmdoNXU=")
    );
    for url in ["https://www.instagram.com/direct/new/?text=a&menu=1", "https://mysku.ru/search/?page=2&user=3"] {
        assert_eq!(url, t(url));
    }
}

#[test]
fn a_page_an_amp_link_names_without_its_scheme_is_a_link() {
    assert_eq!(
        "https://www.example.com/news/1?id=2",
        t("https://www.google.com/amp/s/www.example.com/news/1?id=2&utm_source=x")
    );
    assert_eq!("https://example.com/a", t("https://www.google.com/amp/s/https://example.com/a"));
}

#[test]
fn an_escaped_key_is_matched_as_it_reads() {
    assert_eq!("https://example.com/p?id=1", t("https://example.com/p?utm%5Fsource=x&id=1"));
}

#[test]
fn url_without_tracking_parameters_is_unchanged() {
    let url = "https://example.com/search?q=fcitx&page=2";
    assert_eq!(url, t(url));
}

#[test]
fn a_url_with_nothing_to_remove_is_kept_as_copied() {
    let text = "https://example.com/a b?q=%E4%B8%AD+1&x=a%2526&&y=1%2B1#k=%26 and some text after it";
    assert_eq!(text, t(text));
}

#[test]
fn text_after_the_link_is_no_part_of_it() {
    // not dropped with the tracker it follows
    assert_eq!(
        "https://example.com/page?id=42 看这个\n第二行",
        t("https://example.com/page?id=42&utm_source=x 看这个\n第二行")
    );
}

#[test]
fn chinese_punctuation_straight_after_the_link_ends_it() {
    assert_eq!("https://example.com/page?id=42，看这个", t("https://example.com/page?id=42&utm_source=x，看这个"));
    assert_eq!("https://example.com/page?id=42。」", t("https://example.com/page?id=42&fbclid=abc。」"));
    assert_eq!("https://example.com/page?id=42”他说", t("https://example.com/page?id=42&utm_campaign=y”他说"));
}

#[test]
fn chinese_text_straight_after_a_tracker_is_kept() {
    // removing the tracker would take the text with it, or run the text into id's value
    let text = "https://example.com/page?id=42&utm_source=x看这个";
    assert_eq!(text, t(text));
    let campaign = "https://example.com/page?id=1&utm_campaign=618大促";
    assert_eq!(campaign, t(campaign));
}

#[test]
fn a_tracker_whose_value_is_chinese_from_its_start_is_removed_whole() {
    // no ASCII before the Chinese, so it is the tracker's raw value
    assert_eq!("https://example.com/page?id=42", t("https://example.com/page?id=42&utm_term=输入法"));
}

#[test]
fn chinese_text_run_on_from_a_rewritten_value_keeps_the_clip_as_copied() {
    // the rawRule's or redirect's result would otherwise run into the text
    let path = "https://www.amazon.com/dp/B0X/ref=sr_1中文";
    assert_eq!(path, t(path));
    let redirect = "https://www.google.com/url?q=https%3A%2F%2Fexample.com%2Fa&sa=D看这个";
    assert_eq!(redirect, t(redirect));
}

#[test]
fn chinese_text_run_on_from_a_kept_value_stays_in_it() {
    assert_eq!("https://example.com/page?id=42看这个", t("https://example.com/page?utm_source=a&id=42看这个"));
}

#[test]
fn the_letters_and_numbers_of_the_cjk_blocks_do_not_end_the_link() {
    // 〇 and 々 are in the CJK punctuation block, １ and Ａ in the full-width forms
    assert_eq!(
        "https://example.com/二〇二六年/佐々木?q=二〇二四",
        t("https://example.com/二〇二六年/佐々木?q=二〇二四&utm_source=x")
    );
    assert_eq!(
        "https://example.com/search?q=１２３Ａｂ&page=2",
        t("https://example.com/search?q=１２３Ａｂ&utm_source=x&page=2")
    );
}

#[test]
fn kept_parameters_keep_their_escapes() {
    assert_eq!(
        "https://example.com/search?q=a%26b%2Bc%20d&next=https%3A%2F%2Fexample.org%2F%3Fa%3D1",
        t("https://example.com/search?q=a%26b%2Bc%20d&utm_source=x&next=https%3A%2F%2Fexample.org%2F%3Fa%3D1")
    );
}

#[test]
fn non_ascii_values_survive_a_removal() {
    assert_eq!("https://example.com/搜索?q=中文+输入", t("https://example.com/搜索?q=中文+输入&fbclid=abc"));
}

#[test]
fn fragment_parameters_are_filtered_without_decoding() {
    assert_eq!("https://example.com/page#section=a%26b", t("https://example.com/page#section=a%26b&utm_campaign=x"));
}

#[test]
fn redirect_targets_are_decoded_once_per_layer_of_encoding() {
    assert_eq!(
        "https://example.com/s?q=a%26b",
        t("https://www.google.com/url?q=https%3A%2F%2Fexample.com%2Fs%3Fq%3Da%2526b&sa=D")
    );
    assert_eq!("https://example.com/a", t("https://www.google.com/url?q=https%253A%252F%252Fexample.com%252Fa&sa=D"));
}

#[test]
fn a_redirect_target_in_a_query_value_is_decoded_once_though_its_scheme_is_plain() {
    // its own %26 stays escaped: decoding until nothing changes would split q's value at it
    assert_eq!(
        "https://example.com/s?q=a%26b",
        t("https://www.google.com/url?q=https://example.com/s?q%3Da%2526b&sa=D")
    );
    assert_eq!(
        "https://example.com/p?a=1&b=2",
        t("https://www.google.com/url?q=https://example.com/p?a%3D1%26b%3D2&sa=D")
    );
    assert_eq!(
        "https://www.youtube.com/watch?v=abc",
        t("https://www.google.com/url?q=https://www.youtube.com/watch?v%3Dabc&sa=D")
    );
    assert_eq!(
        "https://example.com/p?a=1",
        t("https://www.googleadservices.com/pagead/aclk?sa=L&adurl=https://example.com/p?a%3D1&ved=0")
    );
}

#[test]
fn a_redirect_target_that_was_never_encoded_is_kept_as_it_is() {
    assert_eq!("https://example.com/s?q=a%26b%2Bc", t("https://href.li/?https://example.com/s?q=a%26b%2Bc"));
    assert_eq!(
        "https://example.com/a?b=%2B1%26c",
        t("https://links.govdelivery.com/track?type=click&enid=ZWFz&https://example.com/a?b=%2B1%26c")
    );
}

#[test]
fn an_encoded_redirect_target_is_decoded_however_its_scheme_reads() {
    assert_eq!(
        "https://example.com/s?q=a%2Bb",
        t("https://l.facebook.com/l.php?u=https%3A%2F%2Fexample.com%2Fs%3Fq%3Da%252Bb&h=AT0")
    );
    assert_eq!(
        "https://example.com/a?b=1",
        t("https://abc.r.us-east-1.awstrack.me/L0/https:%2F%2Fexample.com%2Fa%3Fb=1/1/0100-xyz")
    );
    assert_eq!(
        "https://example.com/a",
        t("https://abc.r.us-east-1.awstrack.me/L0/https:%252F%252Fexample.com%252Fa/1/0100-xyz")
    );
}

#[test]
fn redirect_links_are_unwrapped() {
    assert_eq!(
        "https://example.com/a?b=1",
        t("https://www.google.com/url?q=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1&sa=D")
    );
}

#[test]
fn an_unwrapped_target_is_cleaned_in_turn() {
    assert_eq!(
        "https://example.com/a?id=1",
        t("https://www.google.com/url?q=https%3A%2F%2Fexample.com%2Fa%3Fid%3D1%26utm_source%3Dx&sa=D")
    );
    assert_eq!(
        "https://example.com/a?id=1",
        t(
            "https://www.google.com/url?q=https%3A%2F%2Fl.facebook.com%2Fl.php%3Fu%3Dhttps%253A%252F%252Fexample.com%252Fa%253Fid%253D1%2526utm_source%253Dx%26h%3DAT0&sa=D"
        )
    );
}

#[test]
fn only_so_many_redirects_deep_are_unwrapped() {
    let target = "https://example.com/a";
    let wrapped = |layers: usize| "https://href.li/?".repeat(layers) + target;
    // MAX_REDIRECTS: the sixth layer is the last unwrapped
    assert_eq!(target.to_string(), t(&wrapped(6)));
    assert_eq!(wrapped(1), t(&wrapped(7)));
}

#[test]
fn a_redirect_target_that_does_not_decode_is_left_wrapped() {
    // its stray % would decode to U+FFFD
    assert_eq!(
        "https://www.google.com/url?q=https://example.com/50%off",
        t("https://www.google.com/url?q=https://example.com/50%off&sa=D")
    );
}

#[test]
fn provider_exceptions_are_honoured() {
    // docs.google.com is on the google provider's exception list, so its "ved" stays
    let url = "https://docs.google.com/document/d/x/edit?ved=abc";
    assert_eq!(url, t(url));
    assert_eq!("https://www.google.com/search?q=a", t("https://www.google.com/search?q=a&ved=abc"));
}
#[test]
fn rules_without_providers_are_rejected() {
    assert!(ClearUrls::new("{}").is_err());
}

#[test]
fn every_pattern_of_the_rule_set_compiles() {
    let all = clear_urls();
    assert!(all.providers.len() > 200);
    for p in &all.providers {
        assert!(p.patterns().is_some(), "{}", p.source.url_pattern);
    }
}

#[test]
fn java_classes_are_ascii() {
    let c = super::pattern(r"^a\d[\d-]\.$").unwrap();
    assert!(c.is_match("A1-.") && c.is_match("a12.") && !c.is_match("a١٢."));
}
