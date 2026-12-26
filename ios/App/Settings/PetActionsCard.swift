import SwiftUI

/// 按键字符和快捷键's 宠物 card (Android's PetActionsCard): what tapping, double-tapping and swiping the theme's pet run,
/// wherever it is, and where it was dragged forgotten. An app setting, not the theme's: a theme only says how the pet
/// looks. A pick takes no undo step; 全部恢复默认 takes these too.
struct PetActionsCard: View {
    let editor: SwipeEditor
    /// Written: the page reads the settings again.
    let done: () -> Void
    @Environment(\.colorScheme) private var scheme
    @Environment(\.scenePhase) private var phase
    @State private var hasPet = true
    @State private var spots = Self.stored()
    @State private var reset = false
    // a pick drawn at once: the editor is no state of the view's
    @State private var picks = 0

    /// Settings search's name for the card.
    static let row = "pet_actions"
    private static let spotsKey = "pet_spots"
    private static func stored() -> String { Shared.settings?.string(forKey: spotsKey) ?? "" }
    /// The key swipes' groups, of them what a pet runs.
    static func groups(stored: String?) -> [CommandGroup] {
        let pets = petCommands(stored: stored)
        return swipeCommandGroups(stored: stored).map { CommandGroup(group: $0.group, commands: $0.commands.filter(pets.contains)) }
            .filter { !$0.commands.isEmpty }
    }

    static let names = ["tap": "轻点", "double": "双击", "swipe": "划一下"]

    var body: some View {
        let _ = picks
        let newer = editor.petNewer()
        Section {
            Text("轻点、双击、划一下宠物做什么，宠物在哪儿都管用；站在键盘上面的宠物长按可以拖着换位置").font(.footnote).searched(Self.row)
            if !hasPet { Text("当前主题没有宠物：换成带宠物的主题后才用得上").font(.footnote).foregroundStyle(.secondary) }
            if newer { Text("这些手势是新版本设的，这一版改不了").font(.footnote).foregroundStyle(.secondary) }
            ForEach(editor.petRows(), id: \.gesture) { r in
                let name = Self.names[r.gesture] ?? r.gesture
                CommandLink(title: name, value: r.command.map { CommandNames.all[$0] ?? $0 } ?? "不做什么") {
                    CommandPicker(title: name, groups: Self.groups(stored: r.command), chosen: r.command ?? "", others: [("", "不做什么")]) {
                        pick(r.gesture, $0.isEmpty ? nil : $0)
                    }
                }
                .disabled(!hasPet || newer)
                .accessibilityIdentifier("petGesture-\(r.gesture)")
            }
            Button {
                // as it is now: the keyboard may have been up over this page
                spots = Self.stored()
                guard let cleared = petSpotsCleared(spots: spots) else { return }
                Shared.settings?.set(cleared, forKey: Self.spotsKey)
                spots = cleared
                reset = true
            } label: {
                SettingLabel(title: "宠物位置恢复默认", summary: reset ? "宠物回到主题定的位置了" : "忘掉拖过的位置（竖屏、横屏、贴底、悬浮各记一个）")
            }
            .foregroundStyle(Color.primary)
            .disabled(petSpotsCleared(spots: spots) == nil)
            .accessibilityIdentifier("petSpotsReset")
            .searched("pet_spots_reset")
        } header: { Text("宠物") }
        // dragged in another app's keyboard meanwhile
        .changed(phase) { p in
            guard p == .active, spots != Self.stored() else { return }
            (spots, reset) = (Self.stored(), false)
        }
        .onAppear {
            var source = ThemeSource.shown(systemDark: scheme == .dark, packs: ThemeDrawing.packs)
            #if DEBUG
            // the keyboard's test theme (SceneView's)
            if let test = Shared.settings?.string(forKey: Shared.testThemeKey),
               let t = Shared.container.flatMap({ ThemeSource.read($0.appendingPathComponent("test-themes/" + test), dark: scheme == .dark) }) {
                source = t
            }
            #endif
            hasPet = source.map { themeHasPet(text: $0.text) } ?? false
        }
    }

    private func pick(_ gesture: String, _ command: String?) {
        guard editor.setPet(gesture: gesture, command: command) else { return }
        Shared.settings?.set(editor.settings().pet, forKey: "pet_actions")
        picks += 1
        done()
    }

    /// 「宠物 · 设了 2 个」 on its tab.
    static func edited(_ editor: SwipeEditor) -> Int { editor.petRows().filter { $0.command != nil }.count }
}
