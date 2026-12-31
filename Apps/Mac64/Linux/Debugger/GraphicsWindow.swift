import C64Kit
import CGtk
import Foundation

/// Memory as the VIC-II would draw it: find the characters, sprites and pictures in a game.
@MainActor
final class GraphicsWindow {
    enum Kind: String, CaseIterable {
        case screen = "The screen’s text", characters = "Characters", sprites = "Sprites", bitmap = "A bitmap"
        /// How big each piece is, with any gap after it, and the bytes from one to the next.
        var cell: (width: Int, height: Int, gap: Int, bytes: Int) { self == .sprites ? (24, 21, 1, 64) : self == .characters ? (8, 8, 1, 8) : (8, 8, 0, self == .screen ? 1 : 8) }
        var shape: (across: Int, down: Int) { self == .sprites ? (8, 8) : self == .characters ? (16, 16) : (40, 25) }
    }
    private var m: Machine { .shared }
    private var kind = Kind.screen, address: UInt32 = 0x400
    /// Where the screen's characters come from, and its colours.
    private var set: UInt32 = 0x21000, colours: UInt32 = 0x400
    private var multicolour = false, across = 40, down = 25
    private var image: CGImage?
    private var over: String? { didSet { if over != oldValue { under.text = over ?? "—" } } }
    private var settling = false

    private let picture = DotView(), under = Label("—", style: "numeric")
    private lazy var field = EntryRow("Address", text: "$0400")
    private lazy var kindRow = ComboRow("Show", items: Kind.allCases.map(\.rawValue), selected: 0) { [unowned self] in if !settling { choose(Kind.allCases[$0]) } }
    private lazy var colourRow = SwitchRow("Multicolour") { [unowned self] in if !settling { multicolour = $0 } }
    private lazy var acrossRow = SpinRow("Across", value: 40, range: 1...64) { [unowned self] in if !settling { across = Int($0) } }
    private lazy var downRow = SpinRow("Down", value: 25, range: 1...64) { [unowned self] in if !settling { down = Int($0) } }

    static func make() -> Window {
        let g = GraphicsWindow(), w = g.window()
        w.keep(g)
        return w
    }

    private func window() -> Window {
        picture.shape = 1
        picture.zoom = 2
        picture.area.accessibleLabel("Memory as a picture").align(horizontal: GTK_ALIGN_START, vertical: GTK_ALIGN_START).margin(16)
        let spot = { [unowned self] (x: Double, y: Double) -> String? in
            let c = kind.cell
            return picture.dot(x, y).flatMap { d in
                let (i, j) = (d.x / (c.width + c.gap), d.y / (c.height + c.gap))
                return i < across && j < down ? "$" + hex4(address &+ UInt32((j * across + i) * c.bytes)) : nil
            }
        }
        let motion = MotionController()
        motion.onMotion { [unowned self] x, y in over = spot(x, y) }
        motion.onLeave { [unowned self] in over = nil }
        picture.area.add(motion)
        picture.area.onClick { _, x, y in if let a = spot(x, y) { Clipboard.setText(a) } }

        adw_entry_row_set_show_apply_button(cast(field.widget), 1)
        field.object.on("apply") { [unowned self] in go() }
        field.object.on("entry-activated") { [unowned self] in go() }
        let zoom = Scale(value: 2, range: 1...8, step: 0.25) { [unowned self] in picture.zoom = $0 }.drawValue(false).expand(horizontal: true).accessibleLabel("Zoom")
        let settings = PreferencesPage {
            PreferencesGroup {
                kindRow
                ActionRow("").suffix(Button("What the VIC-II’s Showing") { [unowned self] in choose(nil) }.align(vertical: GTK_ALIGN_CENTER))
            }
            PreferencesGroup {
                field
                ActionRow("By a page").suffix(Box(.horizontal, spacing: 6) {
                    Button(icon: "go-previous-symbolic") { [unowned self] in move(-across * down * kind.cell.bytes) }.tooltip("Back a page")
                    Button(icon: "go-next-symbolic") { [unowned self] in move(across * down * kind.cell.bytes) }.tooltip("On a page")
                }.align(vertical: GTK_ALIGN_CENTER))
                ActionRow("By one").suffix(Box(.horizontal, spacing: 6) {
                    Button(icon: "list-remove-symbolic") { [unowned self] in move(-kind.cell.bytes) }.tooltip("Back one")
                    Button(icon: "list-add-symbolic") { [unowned self] in move(kind.cell.bytes) }.tooltip("On one")
                }.align(vertical: GTK_ALIGN_CENTER))
            }
            PreferencesGroup { colourRow; acrossRow; downRow }
            PreferencesGroup { ActionRow("Zoom").suffix(zoom.size(width: 170)); ActionRow("Under the pointer").suffix(under) }
        }.size(width: 350)
        let split = Paned(.horizontal, start: ScrolledWindow(picture.area).expand().style("dark-view"), end: settings, position: 680).resizes(start: true, end: false).expand()
        let copy = Button(icon: "edit-copy-symbolic") { [unowned self] in if let image { Platform.copy(image) } }.tooltip("Copy the picture")
        let w = toolWindow("Graphics", 1030, 740, header: HeaderBar(title: WindowTitle("Graphics")).end(copy), split)
        w.minimumSize(width: 780, height: 460)
        w.track { [unowned self] in split.isEnabled = m.isOn }
        poll(split, { 100 }, { [unowned self] in asked() }) { [unowned self] i in if let i { image = i; picture.show(i) } }
        w.track { [unowned self] in _ = m.timesOn; MainLoop.after(0) { [weak self] in self?.choose(nil) } }
        return w
    }

    private func move(_ n: Int) { put(UInt32(clamping: max(0, Int(address) + n))) }
    private func put(_ a: UInt32) { address = a; field.text = "$" + hex4(a) }
    private func go() {
        let e = field.text
        Task { if let v = try? await m.host?.answer({ u32($0.object("evaluate", ["expression": e])["value"]) }) { address = v } }
    }
    private struct Shown: Sendable { var mode: Int, screen: UInt32, characters: UInt32, bitmap: UInt32, sprite: UInt32, fat: Bool }
    /// Goes to where the VIC-II finds such things now. With nothing said, whatever it's showing.
    private func choose(_ wanted: Kind?) {
        Task { @MainActor in
            guard let v = try? await m.host?.answer({ s -> Shown in
                let v = s.object("hardware")["vic"] as? JSON ?? [:], sprites = v["sprites"] as? [JSON] ?? []
                let x = sprites.first { $0["on"] as? Bool == true } ?? sprites.first ?? [:]
                return Shown(mode: v["modeNumber"] as? Int ?? 0, screen: u32(v["screen"]), characters: v["charactersInROM"] as? Bool == true ? 0x21000 + (u32(v["characters"]) & 0x800) : u32(v["characters"]),
                             bitmap: u32(v["bitmap"]), sprite: u32(x["address"]), fat: x["multicolour"] as? Bool ?? false)
            }) else { return }
            let k = wanted ?? (v.mode == 2 || v.mode == 3 ? .bitmap : .screen)
            settling = true
            (kind, across, down, set, colours) = (k, k.shape.across, k.shape.down, v.characters, v.screen)
            switch k {
            case .screen: put(v.screen); multicolour = v.mode == 1
            case .characters: put(v.characters); multicolour = v.mode == 1
            case .bitmap: put(v.bitmap); multicolour = v.mode == 3
            case .sprites: put(v.sprite); multicolour = v.fat
            }
            (kindRow.selected, colourRow.isOn, acrossRow.value, downRow.value) = (Kind.allCases.firstIndex(of: k)!, multicolour, Double(across), Double(down))
            settling = false
        }
    }

    /// What it shows now, for the emulation thread to draw.
    private func asked() -> @Sendable (C64) throws -> CGImage? {
        let (k, at, a, d, multi, set, colours) = (kind, address, across, down, multicolour, self.set, self.colours)
        return { s in
            // (It sees the RAM, whatever ROMs the processor has in front of it.)
            func look(_ at: UInt32, _ n: Int) -> [UInt8] { s.peek(at < 0x10000 ? 0x10000 + at : at, n) }
            let v = s.object("hardware")["vic"] as? JSON ?? [:], cell = k.cell, n = a * d
            let inks = C64Kit.Ink.all.map { 0xFF00_0000 | ($0.rgb & 0xFF) << 16 | $0.rgb & 0xFF00 | $0.rgb >> 16 & 0xFF }
            guard inks.count == 16 else { return nil }
            func ink(_ x: Any?) -> UInt32 { inks[(x as? JSON)?["number"] as? Int ?? 0] }
            let back = (v["background"] as? [JSON] ?? []).map(ink), pair = (v["spriteColours"] as? [JSON] ?? []).map(ink)
            guard back.count == 4, pair.count == 2 else { return nil }
            let data = look(at, n * cell.bytes), glyphs = k == .screen ? look(set, 2048) : [], over = k == .bitmap ? look(colours, n) : [], ram = s.peek(0x20000, 1024)
            let light = back[0] == inks[1] ? inks[0] : inks[1]
            let (w, h) = (a * (cell.width + cell.gap), d * (cell.height + cell.gap))
            var px = [UInt32](repeating: 0xFF20_2020, count: w * h)
            for c in 0..<n {
                let nibble = inks[Int(ram[c & 1023] & 15)]
                var four = [back[0], back[1], back[2], light], two = [back[0], light], fat = multi
                switch k {
                case .screen:
                    two[1] = nibble
                    four[3] = inks[Int(ram[c & 1023] & 7)]
                    // (Only those whose colour says so are multicoloured.)
                    fat = multi && ram[c & 1023] & 8 != 0
                case .bitmap:
                    let (hi, lo) = (inks[Int(over[c] >> 4)], inks[Int(over[c] & 15)])
                    (two, four) = ([lo, hi], [back[0], hi, lo, nibble])
                case .sprites: four = [back[0], pair[0], light, pair[1]]
                case .characters: break
                }
                for y in 0..<cell.height {
                    for b in 0..<(cell.width / 8) {
                        let v = k == .screen ? glyphs[Int(data[c]) * 8 + y] : data[c * cell.bytes + y * (cell.width / 8) + b]
                        let to = (c / a * (cell.height + cell.gap) + y) * w + c % a * (cell.width + cell.gap) + b * 8
                        for x in 0..<8 { px[to + x] = fat ? four[Int(v >> (6 - (x & 6)) & 3)] : two[Int(v >> (7 - x) & 1)] }
                    }
                }
            }
            return CGImage.pixels(px, width: w, height: h)
        }
    }
}
