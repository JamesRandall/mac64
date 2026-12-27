import C64Kit
import SwiftUI

/// Memory as the VIC-II would draw it: find the characters, sprites and pictures in a game.
struct GraphicsView: View {
    enum Kind: String, CaseIterable, Identifiable {
        case screen = "The screen’s text", characters = "Characters", sprites = "Sprites", bitmap = "A bitmap"
        var id: Self { self }
        /// How big each piece is, with any gap after it, and the bytes from one to the next.
        var cell: (width: Int, height: Int, gap: Int, bytes: Int) { self == .sprites ? (24, 21, 1, 64) : self == .characters ? (8, 8, 1, 8) : (8, 8, 0, self == .screen ? 1 : 8) }
        var shape: (across: Int, down: Int) { self == .sprites ? (8, 8) : self == .characters ? (16, 16) : (40, 25) }
    }
    @State private var machine = Machine.shared
    @State private var kind = Kind.screen
    @State private var address: UInt32 = 0x400
    @State private var field = "$0400"
    /// Where the screen's characters come from.
    @State private var set: UInt32 = 0x21000
    @State private var colours: UInt32 = 0x400
    @State private var multicolour = false
    @State private var across = 40
    @State private var down = 25
    @State private var zoom = 2.0
    @State private var image: CGImage?
    @State private var over: String?

    var body: some View {
        let c = kind.cell, w = across * (c.width + c.gap), h = down * (c.height + c.gap)
        HSplitView {
            ScrollView([.horizontal, .vertical]) {
                if let image {
                    Image(decorative: image, scale: 1).resizable().interpolation(.none)
                        .frame(width: Double(w) * zoom, height: Double(h) * zoom)
                        .onContinuousHover { p in
                            guard case .active(let at) = p, at.x >= 0, at.y >= 0 else { return over = nil }
                            let x = Int(at.x / zoom), y = Int(at.y / zoom), n = y / (c.height + c.gap) * across + x / (c.width + c.gap)
                            over = x < w && y < h ? "$\(hex4(address &+ UInt32(n * c.bytes)))" : nil
                        }
                        .onTapGesture { if let over { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(over, forType: .string) } }
                        .padding(16)
                        .accessibilityLabel("Memory from \(field) as a picture")
                }
            }
            .frame(minWidth: 420, maxWidth: .infinity, maxHeight: .infinity)
            .background(Color(white: 0.12))
            Form {
                Section {
                    Picker("Show", selection: Binding(get: { kind }, set: { choose($0) })) { ForEach(Kind.allCases) { Text($0.rawValue).tag($0) } }
                    Button("What the VIC-II’s Showing") { choose(nil) }
                }
                Section {
                    TextField("Address", text: $field).onSubmit { go() }
                    HStack { Text("By a page"); Spacer(); Button("◀︎") { move(-across * down * kind.cell.bytes) }; Button("▶︎") { move(across * down * kind.cell.bytes) } }
                    HStack { Text("By one"); Spacer(); Button("−") { move(-kind.cell.bytes) }; Button("+") { move(kind.cell.bytes) } }
                }
                Section {
                    Toggle("Multicolour", isOn: $multicolour)
                    Stepper("Across: \(across)", value: $across, in: 1...64)
                    Stepper("Down: \(down)", value: $down, in: 1...64)
                }
                Section { Slider(value: $zoom, in: 1...8) { Text("Zoom") }; LabeledContent("Under the pointer", value: over ?? "—") }
            }
            .formStyle(.grouped).frame(minWidth: 270, idealWidth: 290, maxWidth: 330)
        }
        .frame(minWidth: 740, minHeight: 460)
        .navigationTitle("Graphics")
        .toolbar { Button { copy() } label: { Label("Copy", systemImage: "doc.on.doc") }.help("Copy the picture") }
        .disabled(!machine.isOn)
        .task { choose(nil); while !Task.isCancelled { await draw(); try? await Task.sleep(for: .milliseconds(100)) } }
    }

    private func move(_ n: Int) { put(UInt32(clamping: max(0, Int(address) + n))) }
    private func put(_ a: UInt32) { address = a; field = "$" + hex4(a) }
    private func go() { let e = field; machine.host?.send { s in
        let v = u32(s.object("evaluate", ["expression": e])["value"])
        Task { @MainActor in address = v }
    } }
    /// Goes to where the VIC-II finds such things now. With nothing said, whatever it's showing.
    private func choose(_ wanted: Kind?) {
        machine.host?.send { s in
            let v = s.object("hardware")["vic"] as? JSON ?? [:]
            let mode = v["modeNumber"] as? Int ?? 0, sprites = v["sprites"] as? [JSON] ?? []
            let (screen, characters, bitmap) = (u32(v["screen"]), v["charactersInROM"] as? Bool == true ? 0x21000 + (u32(v["characters"]) & 0x800) : u32(v["characters"]), u32(v["bitmap"]))
            Task { @MainActor in
                let k = wanted ?? (mode == 2 || mode == 3 ? .bitmap : .screen)
                (kind, across, down, set, colours) = (k, k.shape.across, k.shape.down, characters, screen)
                switch k {
                case .screen: put(screen); multicolour = mode == 1
                case .characters: put(characters); multicolour = mode == 1
                case .bitmap: put(bitmap); multicolour = mode == 3
                case .sprites:
                    let x = sprites.first { $0["on"] as? Bool == true } ?? sprites.first ?? [:]
                    put(u32(x["address"]))
                    multicolour = x["multicolour"] as? Bool ?? false
                }
            }
        }
    }

    private func draw() async {
        let (k, at, a, d, multi, set, colours) = (kind, address, across, down, multicolour, self.set, self.colours)
        let r = try? await machine.host?.answer { s -> CGImage? in
            // (It sees the RAM, whatever ROMs the processor has in front of it.)
            func look(_ at: UInt32, _ n: Int) -> [UInt8] { s.peek(at < 0x10000 ? 0x10000 + at : at, n) }
            let v = s.object("hardware")["vic"] as? JSON ?? [:], cell = k.cell, n = a * d
            let inks = Ink.all.map { 0xFF00_0000 | ($0.rgb & 0xFF) << 16 | $0.rgb & 0xFF00 | $0.rgb >> 16 & 0xFF }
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
        if let i = r ?? nil { image = i }
    }
    private func copy() {
        guard let image else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.writeObjects([NSImage(cgImage: image, size: .zero)])
    }
}
