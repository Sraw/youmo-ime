/// The clipboard's words, Android's; by the names the Rust rules give.
enum ClipWords {
    static let lines = ["Favorite": "收藏", "Unfavorite": "取消收藏", "MoveFirst": "移到最前", "Split": "切词", "Edit": "编辑",
                        "SaveQuickPhrase": "存为快速输入", "Share": "分享", "Delete": "删除"]
    /// The filter's, by the bits the Rust rules give; 0 for all.
    static let kinds: [(UInt32, String)] = [(0, "全部"), (1, "号码"), (2, "链接"), (4, "地址")]
    static let noFavorites = ["LongPressARecent": "在「最近」里长按一条，选「收藏」",
                              "TurnOnHistory": "打开「记录剪贴板历史」，复制后在「最近」里长按收藏",
                              "LimitIsZero": "剪贴板历史上限是 0，复制的内容不会留下。调大上限后，在「最近」里长按收藏"]
    static let unfavorited = ["dropped": "已取消收藏并删除：「最近」不保留", "moved": "已取消收藏，放回「最近」", "merged": "已取消收藏"]
    static let favorited = ["added": "已收藏", "sensitive": "已收藏（敏感内容不进备份）", "already": "已在收藏里", "gone": "这一条已经删除", "full": "收藏已经满了：一共最多约 70 万字"]
    /// Beside a quick phrase saved in the keyboard, till it is given a keyword in the app.
    static let phraseNote = "键盘上存的"
    /// Android's a11y_sensitive_hidden, said for the dots.
    static let hidden = "敏感内容，已隐藏"
    static let noRoom = "没放回：收藏已经满了，一共最多约 70 万字"
    static let trimmed = "已保存。剪贴板一共最多约 70 万字，「最近」里较早的几条删掉了"
    static let unsaved = ["blank": "内容不能为空", "long": "没存下：一条最多 10 万字", "gone": "没存下：这一条已经删除",
                          "full": "没存下：剪贴板满了，一共最多约 70 万字"]
}
