import SwiftUI

/// 滑动图标位置: a way picked (those on), then one of nine places on a big key; a place another way on has is greyed
/// and says which (youmo-scene's mark_places, as Android's and HarmonyOS's pages have it).
struct SwipePlacesView: View {
    private static let ways = [("up", "上滑"), ("down", "下滑"), ("left", "左滑"), ("right", "右滑")]
    private static let defaults = ["TopRight", "TopLeft", "Left", "Right"]
    private static let names = ["TopRight": "右上", "BottomRight": "右下", "TopLeft": "左上", "BottomLeft": "左下", "Top": "顶部",
                                "Bottom": "底部", "Left": "左侧", "Right": "右侧", "None": "不显示"]
    private static let spots: [(String, Alignment)] = [("TopLeft", .topLeading), ("Top", .top), ("TopRight", .topTrailing),
                                                       ("Left", .leading), ("Right", .trailing), ("BottomLeft", .bottomLeading),
                                                       ("Bottom", .bottom), ("BottomRight", .bottomTrailing)]

    @State private var on = Self.readOn()
    @State private var at = Self.readAt()
    @State private var way = 0

    private static func readOn() -> [Bool] {
        zip(ways, [true, true, false, false]).map { w, none in Shared.settings?.object(forKey: "swipe_\(w.0)") as? Bool ?? none }
    }

    private static func readAt() -> [String] {
        zip(ways, defaults).map { w, none in Shared.settings?.string(forKey: "swipe_\(w.0)_position") ?? none }
    }

    var body: some View {
        let shown = on.indices.filter { on[$0] }
        let places = markPlaces(on: on, positions: at)
        Form {
            if shown.isEmpty {
                Text("滑动方向都关着，先在「滑动方向」里打开。")
            } else {
                Section {
                    Picker("方向", selection: $way) {
                        ForEach(shown, id: \.self) { Text(Self.ways[$0].1).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    .accessibilityIdentifier("places-way")
                }
                Section {
                    ZStack {
                        RoundedRectangle(cornerRadius: 14).fill(Color.secondary.opacity(0.12))
                        Text("A").font(.system(size: 44))
                        ForEach(Self.spots, id: \.0) { spot in
                            place(spot.0, places).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: spot.1)
                        }
                    }
                    .frame(height: 200)
                    .padding(.vertical, 6)
                    place("None", places).frame(maxWidth: .infinity)
                } footer: {
                    Text("灰掉的位置已经给了别的方向。")
                }
            }
        }
        .navigationTitle("滑动图标位置")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear {
            on = Self.readOn()
            at = Self.readAt()
            if !on[way] { way = on.firstIndex(of: true) ?? 0 }
        }
    }

    private func place(_ position: String, _ places: [MarkPlace]) -> some View {
        let picked = at[way] == position
        let holder = places.first { $0.position == position }.map { Int($0.way) } ?? -1
        let taken = !picked && holder >= 0 && holder != way
        let name = Self.names[position] ?? position
        return Button {
            Shared.settings?.set(position, forKey: "swipe_\(Self.ways[way].0)_position")
            at = Self.readAt()
        } label: {
            VStack(spacing: 0) {
                Text(name).font(.footnote)
                if taken { Text("\(Self.ways[holder].1)在这里").font(.caption2) }
            }
            .padding(.horizontal, 8).padding(.vertical, 4)
            .background(picked ? Color.accentColor.opacity(0.3) : Color(.systemBackground), in: RoundedRectangle(cornerRadius: 6))
            .overlay(RoundedRectangle(cornerRadius: 6).stroke(picked ? Color.accentColor : Color.secondary.opacity(0.4)))
        }
        .buttonStyle(.plain)
        .disabled(taken)
        .opacity(taken ? 0.45 : 1)
        .accessibilityIdentifier("place-\(position)")
        .accessibilityValue(picked ? "已选" : taken ? "\(Self.ways[holder].1)在这里" : "")
        .accessibilityAddTraits(picked ? .isSelected : [])
    }
}
