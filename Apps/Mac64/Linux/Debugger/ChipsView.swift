import C64Kit
import CGtk
import Foundation

/// What the chips are doing, at the debugger's side.
@MainActor
enum ChipsView {
    private static var d: DebuggerModel { Machine.shared.debugger }

    static func make() -> Widget {
        let inks = DrawingArea(width: 270, height: 22) { _, _, _ in }, vic = FactsView(), sid = FactsView(), rest = FactsView(), last = FactsView()
        let short = ["B", "0", "1", "2", "3", "S1", "S2"], names = ["The border", "Background 0", "Background 1", "Background 2", "Background 3", "The sprites’ first shared colour", "Their second"]
        var pens: [JSON] = []
        inks.setDraw { c, w, _ in
            let across = (w + 3) / Double(max(1, pens.count))
            for (n, k) in pens.enumerated() {
                let x = Double(n) * across
                c.paint(Paint(Int(u32(k["rgb"]))))
                c.roundedRectangle(x, 0, across - 3, 22, radius: 3)
                c.fill()
                outlined(c, short[min(n, 6)], x + (across - 3) / 2, 11)
            }
        }
        inks.accessibleLabel("The VIC-II’s colours")
        let motion = MotionController()
        motion.onMotion { x, _ in
            let n = Int(x / ((Double(inks.width) + 3) / Double(max(1, pens.count))))
            if pens.indices.contains(n) { inks.tooltip("\(names[min(n, 6)]): \(pens[n]["name"] as? String ?? "")") }
        }
        inks.add(motion)

        // The memory map, 4K at a time.
        var map: [String] = []
        let shades: [String: Paint] = ["RAM": Ink.green, "BASIC": Ink.blue, "KERNAL": Ink.purple, "I/O": Ink.orange, "Cartridge": Ink.red, "Characters": Ink.teal]
        let memory = DrawingArea(width: 270, height: 18) { c, w, h in
            for (n, k) in map.enumerated() {
                let across = (w + 1) / 16, x = Double(n) * across
                c.paint(shades[k] ?? Paint(0.5, 0.5, 0.5), 0.55)
                c.rectangle(x, 0, across - 1, h); c.fill()
                outlined(c, String(n, radix: 16).uppercased(), x + across / 2, h / 2)
            }
        }.accessibleLabel("The memory map")
        let over = MotionController()
        over.onMotion { x, _ in
            let n = Int(x / ((Double(memory.width) + 1) / 16))
            if map.indices.contains(n) { memory.tooltip("$\(String(n, radix: 16).uppercased())000: \(map[n])") }
        }
        memory.add(over)

        let title = Label("VIC-II", style: "heading").xalign(0), sound = Label("SID", style: "heading").xalign(0)
        let box = Box(.vertical, spacing: 16) {
            Box(.vertical, spacing: 5) { title; inks; vic.box }
            Box(.vertical, spacing: 5) { Label("Sprites", style: "heading").xalign(0); sprites() }
            Box(.vertical, spacing: 5) { sound; Label("Click a voice to silence it.", style: "caption", "dim-label").xalign(0); voices(); sid.box }
            rest.box
            Box(.vertical, spacing: 5) { Label("Memory Map", style: "heading").xalign(0); memory }
            last.box
        }
        box.track {
            _ = d.hardwareNumber
            let h = d.hardware, v = part(h, "vic"), p = part(h, "sid"), t = part(h, "tape")
            title.text = "VIC-II (\(v["model"] ?? ""))"
            sound.text = "SID (\(p["model"] ?? ""))"
            pens = [part(v, "border")] + (v["background"] as? [JSON] ?? []) + (v["spriteColours"] as? [JSON] ?? [])
            map = h["memory"] as? [String] ?? []
            inks.queueDraw()
            memory.queueDraw()
            vic.show([Facts("", [
                ("Mode", "\(v["mode"] ?? "")"),
                ("Beam", "line \(v["line"] ?? 0), cycle \(v["cycle"] ?? 0)\(yes(v["badLine"]) ? ", a bad line" : "")"),
                ("Interrupt at line", "\(v["raster"] ?? 0)"),
                ("Interrupts wanted", ((v["interruptsWanted"] as? [String]) ?? []).joined(separator: ", ")),
                ("Screen", "$\(hex4(u32(v["screen"]))), \(v["columns"] ?? 40) × \(v["rows"] ?? 25)"),
                ("Characters", yes(v["charactersInROM"]) ? "in ROM" : "$\(hex4(u32(v["characters"])))"),
                ("Bitmap", "$\(hex4(u32(v["bitmap"])))"),
                ("Scrolled", "\(v["scrollX"] ?? 0) across, \(v["scrollY"] ?? 0) down")])])
            sid.show([Facts("", [("Volume", "\(p["volume"] ?? 0)"), ("Filter", ((p["filter"] as? [String]) ?? []).joined(separator: ", ") + " at \(p["cutoff"] ?? 0), resonance \(p["resonance"] ?? 0)")])])
            rest.show((h["cia"] as? [JSON] ?? []).enumerated().map { n, c in
                Facts("CIA \(n + 1) (\(c["interrupts"] ?? ""))", ["timerA", "timerB"].map { k in
                    let x = part(c, k)
                    return (k == "timerA" ? "Timer A" : "Timer B", "\(x["value"] ?? 0) of \(x["latch"] ?? 0)\(yes(x["running"]) ? "" : ", stopped")")
                } + [("Clock", "\(c["time"] ?? "")"), ("Ports", "A \(hex2(c["portA"]))  B \(hex2(c["portB"]))")])
            })
            var seen: [String] = []
            for k in map where k != "RAM" && !seen.contains(k) { seen.append(k) }
            let drives = (h["drives"] as? [JSON] ?? []).filter { yes($0["on"]) }.map { v in
                ("Drive \(v["number"] ?? 8)", [v["disc"] as? String ?? "empty", (v["track"] as? Double).map { "track \($0.formatted())" }, v["status"] as? String].compactMap(\.self).joined(separator: ", "))
            }
            let cartridge = (h["cartridge"] as? JSON).map { ("Cartridge", "\($0["type"] ?? ""), bank \($0["bank"] ?? 0) of \($0["banks"] ?? 0)") }
            let reu = (h["reu"] as? JSON).map { ("Memory expansion", "\($0["size"] ?? 0)K, at $\(hex4(u32($0["address"])))") }
            let tape = yes(t["tape"]) ? "\(yes(t["motor"]) ? "motor on" : "motor off"), \(Int(t["seconds"] as? Double ?? 0)) of \(Int(t["length"] as? Double ?? 0)) s" : "none"
            last.show([Facts("", [("ROMs and I/O in", seen.joined(separator: ", ")), cartridge, reu]), Facts("Tape and Discs", [("Tape", tape)] + drives)])
        }
        box.onMap { d.wantsHardware = true; d.refresh() }
        box.onUnmap { d.wantsHardware = false }
        return ScrolledWindow(box.margin(14), horizontal: GTK_POLICY_NEVER)
    }

    /// White on whatever's behind it, in the middle of there.
    private static func outlined(_ c: Cairo, _ s: String, _ x: Double, _ y: Double) {
        let size = c.measure(s, font: "Sans Bold 7")
        for (dx, dy, shade) in [(1.0, 0.0, 0.0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)] {
            c.color(shade, shade, shade, shade == 0 ? 0.6 : 1)
            c.text(s, x: x - size.width / 2 + dx, y: y - size.height / 2 + dy, font: "Sans Bold 7")
        }
    }

    /// The eight of them: their colours, where they are, and where their pictures are in memory.
    private static func sprites() -> Widget {
        let rows = Box(.vertical, spacing: 1)
        for n in 0..<8 {
            var colour = Paint(0, 0, 0), at: UInt32 = 0
            let swatch = DrawingArea(width: 12, height: 12) { c, w, h in c.paint(colour); c.roundedRectangle(0, 0, w, h, radius: 3); c.fill() }.align(vertical: GTK_ALIGN_CENTER)
            let place = Label("", style: "numeric").xalign(0), how = Label("", style: "dim-label").xalign(0).ellipsize().expand(horizontal: true)
            let show = Button("$0000") { d.memoryTop = at }.style("flat", "numeric", "sprite").tooltip("Show it in memory")
            let row = Box(.horizontal, spacing: 6) { swatch; Label("\(n)", style: "heading"); place; how; show }
            row.track {
                _ = d.hardwareNumber
                let all = part(d.hardware, "vic")["sprites"] as? [JSON] ?? [], x = all.indices.contains(n) ? all[n] : [:]
                (colour, at) = (Paint(Int(u32(part(x, "colour")["rgb"]))), u32(x["address"]))
                place.text = "\(x["x"] ?? 0), \(x["y"] ?? 0)"
                how.text = [("multicolour", "multi"), ("wide", "wide"), ("tall", "tall"), ("behind", "behind")].filter { yes(x[$0.0]) }.map(\.1).joined(separator: " ")
                show.label = "$" + hex4(at)
                row.setStyle("off-sprite", !yes(x["on"]))
                swatch.queueDraw()
            }
            rows.append(row)
        }
        return rows
    }

    /// The SID's three, each a button to silence it.
    private static func voices() -> Widget {
        let row = Box(.horizontal, spacing: 8).homogeneous()
        for n in 0..<3 {
            var level = 0.0, off = false
            let meter = DrawingArea(width: 60, height: 40) { _, _, _ in }
            meter.setDraw { [unowned meter] c, w, h in
                c.foreground(of: meter, alpha: 0.1)
                c.roundedRectangle(0, 0, w, h, radius: 4)
                c.fill()
                let high = h * min(1, level)
                guard high > 0.5 else { return }
                c.paint(off ? Paint(0.5, 0.5, 0.5) : Ink.green)
                c.roundedRectangle(0, h - high, w, high, radius: min(4, high / 2))
                c.fill()
            }
            let name = Label("\(n + 1)", style: "caption-heading"), note = Label("", style: "caption", "dim-label"), wave = Label("", style: "caption", "dim-label").ellipsize()
            let shape = Label("", style: "caption", "dim-label", "mono").tooltip("Attack, decay, sustain and release")
            let b = Button(child: Box(.vertical, spacing: 3) { meter; name; note; wave; shape }) { d.run("options", ["mutedChannels": (d.hardware["mutedChannels"] as? Int ?? 0) ^ 1 << n]) }.style("flat")
            b.track {
                _ = d.hardwareNumber
                let all = part(d.hardware, "sid")["voices"] as? [JSON] ?? [], v = all.indices.contains(n) ? all[n] : [:]
                level = Double(v["envelope"] as? Int ?? 0) / 255
                off = (d.hardware["mutedChannels"] as? Int ?? 0) >> n & 1 != 0
                name.setStyle("off", off)
                note.text = "\(Int(v["hertz"] as? Double ?? 0)) Hz"
                wave.text = v["waveform"] as? String ?? ""
                shape.text = "\(v["attack"] ?? 0) \(v["decay"] ?? 0) \(v["sustain"] ?? 0) \(v["release"] ?? 0)"
                b.accessibleLabel("Voice \(n + 1), \(off ? "silenced" : "heard")")
                meter.queueDraw()
            }
            row.append(b)
        }
        return row
    }

    private static func part(_ h: JSON, _ k: String) -> JSON { h[k] as? JSON ?? [:] }
    private static func yes(_ v: Any?) -> Bool { v as? Bool ?? false }
    private static func hex2(_ v: Any?) -> String { String(format: "%02X", u32(v)) }
}
