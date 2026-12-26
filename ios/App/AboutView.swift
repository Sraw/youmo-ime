import SwiftUI

/// 关于, as HarmonyOS's: the version, the help, the privacy policy, the licences, what the build is made of, 开发者, and where to tell us of a problem; at
/// the foot the ICP filing number once the build has one, as apps in China mainland show it.
struct AboutView: View {
    private static let repository = "https://github.com/Sraw/youmo-ime"
    /// Where a filing number is looked up (MIIT's), opened by the number as is common: a link of the app's, not the
    /// keyboard's, which opens nothing (App Store rule 4.4.1).
    static let filingSite = URL(string: "https://beian.miit.gov.cn/")!

    /// 「ICP备案号：…」 for [number], nil for none or blank: the line is not there till a number is set.
    static func icpLine(_ number: String?) -> String? {
        guard let n = number?.trimmingCharacters(in: .whitespacesAndNewlines), !n.isEmpty else { return nil }
        return "ICP备案号：\(n)"
    }

    /// Info.plist's YoumoICPNumber (project.yml), empty till the filing is done; DEBUG: `-icpNumber <n>` for the tests.
    static var icpNumber: String? {
        #if DEBUG
        if let n = UserDefaults.standard.string(forKey: "icpNumber") { return n }
        #endif
        return Bundle.main.object(forInfoDictionaryKey: "YoumoICPNumber") as? String
    }

    /// The privacy policy: [hosted] (Info.plist's YoumoPrivacyPolicyURL, the page the store links) when it is an https
    /// address, else the repository's PRIVACY.md.
    static func privacyPolicy(_ hosted: String?) -> URL {
        if let h = hosted?.trimmingCharacters(in: .whitespacesAndNewlines), let url = URL(string: h), url.scheme == "https",
           url.host != nil { return url }
        return URL(string: repository + "/blob/HEAD/PRIVACY.md")!
    }

    /// The source this build was made from: [tag]'s (Info.plist's YoumoSourceTag), the repository where it has none.
    static func source(_ tag: String?) -> (summary: String, url: URL) {
        let licence = "LGPL-2.1-or-later"
        guard let tag, !tag.isEmpty else { return (licence, URL(string: repository)!) }
        return ("\(licence)，这一版的标签 \(tag)", URL(string: "\(repository)/tree/\(tag)")!)
    }

    private static func info(_ key: String) -> String { Bundle.main.object(forInfoDictionaryKey: key) as? String ?? "" }

    /// The commit it was built from and its time, and the data's releases (version.sh).
    static var commit: String { info("YoumoCommit") }
    static var committed: Date { Date(timeIntervalSince1970: Double(info("YoumoCommitTime")) ?? 0) }
    static var data: String { info("YoumoData") }

    /// [commit]'s page; nil for a build made without git.
    static func commitPage(_ commit: String) -> URL? {
        guard !commit.isEmpty, commit.allSatisfy(\.isHexDigit) else { return nil }
        return URL(string: "\(repository)/commit/\(commit)")
    }

    /// 这一版已超过半年, by the words' and the model's releases as Android: not by the English list, not made anew each month.
    static func outdated(_ data: String, committed: Date, now: Date) -> Bool {
        dataStale(releases: Array(data.components(separatedBy: ", ").prefix(2)), builtAt: Int64(committed.timeIntervalSince1970 * 1000),
                  now: Int64(now.timeIntervalSince1970 * 1000))
    }

    /// DEBUG: `-daysLater <n>` for the tests.
    static var outdated: Bool {
        var now = Date()
        #if DEBUG
        now.addTimeInterval(UserDefaults.standard.double(forKey: "daysLater") * 86400)
        #endif
        return outdated(data, committed: committed, now: now)
    }

    static var version: String {
        return "\(info("CFBundleShortVersionString"))（\(info("CFBundleVersion"))）"
    }

    var body: some View {
        List {
            Section {
                VStack(spacing: 6) {
                    // the file the build puts beside the catalog, which gives no icon by its name
                    if let icon = UIImage(named: "AppIcon60x60") {
                        Image(uiImage: icon).resizable().frame(width: 72, height: 72)
                            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                            .accessibilityHidden(true)
                    }
                    Text("幽默输入法").font(.title3.weight(.medium))
                    Text("版本 \(Self.version)").font(.footnote).foregroundStyle(.secondary).textSelection(.enabled)
                        .accessibilityIdentifier("about-version")
                }
                .frame(maxWidth: .infinity)
                .listRowBackground(Color.clear)
            }
            Section {
                link("使用说明", "每个设置、每种输入法怎么用", "/blob/HEAD/docs/README.md", id: "about-help").searched("help")
                link("隐私政策", "不联网，不收集任何数据",
                     Self.privacyPolicy(Bundle.main.object(forInfoDictionaryKey: "YoumoPrivacyPolicyURL") as? String), id: "privacyPolicy").searched("privacy_policy")
                NavigationLink { LicensesView() } label: { SettingLabel(title: "开源软件许可", summary: "用到的库、词典和模型") }
                    .accessibilityIdentifier("licenses")
                    .searched("open_source_licenses")
                let source = Self.source(Bundle.main.object(forInfoDictionaryKey: "YoumoSourceTag") as? String)
                link("源代码", source.summary, source.url, id: "about-source").searched("source_code")
            } footer: {
                Text("有箭头的用浏览器打开。")
            }
            Section("版本") {
                NavigationLink { IntroListView() } label: { SettingLabel(title: "版本介绍", summary: "每个版本的新功能") }
                    .accessibilityIdentifier("version_intros")
                fact("基础数据", Self.data, id: "about-data").searched("engine_data")
                fact("提交时间", Self.time(Self.committed), id: "about-commit-time")
                if let page = Self.commitPage(Self.commit) {
                    link("构建 Git 哈希", Self.commit, page, id: "about-commit")
                } else {
                    fact("构建 Git 哈希", Self.commit, id: "about-commit")
                }
            }
            Section {
                link("反馈问题", "写明上面的版本号、iPhone 型号、iOS 版本，和怎样能重现", "/issues", id: "about-feedback").searched("own_feedback")
                NavigationLink { DeveloperView() } label: { SettingLabel(title: "开发者", summary: "日志、编辑器信息检查器、引擎出错次数") }
                    .accessibilityIdentifier("developer")
                    .searched("developer")
            }
            if let icp = Self.icpLine(Self.icpNumber) {
                Section {
                    Link(icp, destination: Self.filingSite)
                        .font(.footnote).foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity)
                        .listRowBackground(Color.clear)
                        .accessibilityIdentifier("about-icp")
                }
            }
        }
        .navigationTitle("关于")
        .navigationBarTitleDisplayMode(.inline)
    }

    private static func time(_ date: Date) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "zh_CN")
        f.dateStyle = .medium
        f.timeStyle = .short
        return f.string(from: date)
    }

    private func fact(_ title: String, _ value: String, id: String) -> some View {
        SettingLabel(title: title, summary: value).textSelection(.enabled)
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier(id)
    }

    private func link(_ title: String, _ summary: String, _ path: String, id: String) -> some View {
        link(title, summary, URL(string: Self.repository + path)!, id: id)
    }

    private func link(_ title: String, _ summary: String, _ url: URL, id: String) -> some View {
        Link(destination: url) {
            HStack {
                SettingLabel(title: title, summary: summary).foregroundStyle(Color.primary)
                Spacer()
                Image(systemName: "arrow.up.right").font(.footnote).foregroundStyle(Color(.tertiaryLabel)).accessibilityHidden(true)
            }
        }
        .accessibilityIdentifier(id)
    }
}

/// First on the home page once the words and models this version brought are old, as Android's card; the App Store has the
/// next one.
struct DataOutdated: View {
    var body: some View {
        Section {
            SettingLabel(title: "这一版已超过半年", summary: "新词随新版本发布，到 App Store 看看有没有更新")
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier("data-outdated")
        }
    }
}
