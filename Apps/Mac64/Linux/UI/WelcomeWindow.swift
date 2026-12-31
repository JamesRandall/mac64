import C64Kit
import CGtk
import Foundation

/// The first thing Mac64 shows (unless Preferences says otherwise): its
/// three parts, the C64, the Game Library and the debugger, and things
/// worth trying.
@MainActor
enum WelcomeWindow {
    private static var m: Machine { .shared }
    private static func go(_ run: () -> Void) { run(); Windows.dismiss(.welcome) }
    private static func play(_ n: Int) { if let u = Included.all[n].url { m.open(u) } }

    static func make() -> Window {
        let hero = Box(.horizontal, spacing: 32) {
            Box(.vertical, spacing: 12) {
                Label("Welcome to", style: "title-2", "dim-label").xalign(0)
                Label(App.name, style: "hero").xalign(0)
                Label("The best-selling home computer of them all, on your computer. Load a disc, write some BASIC, or take the whole machine apart while it runs.", style: "title-4", "dim-label").xalign(0).wrap().maxWidthChars(48)
                KeyStripe.make().margin(top: 4)
            }.expand(horizontal: true).align(vertical: GTK_ALIGN_CENTER)
            LiveScreen.make().align(vertical: GTK_ALIGN_CENTER)
        }
        let cards = Box(.horizontal, spacing: 18) {
            card("first", "The C64", "64K, eight sprites and the SID, timed to the cycle, with discs, tapes and cartridges. Everything loads in seconds. Rewind when it goes wrong.", Art.wedge()) {
                if let g = GameLibrary.shared.recent.first { Button("Play \(g.title)") { go { m.open(g.url) } }.tooltip("The last thing you played, from the start") }
                Button("Open a Disc or Tape…") { m.openFile() }.tooltip("D64, D71, D81, G64, TAP, T64 or CRT, or a program: PRG, BAS, ASM or SID")
                Button("Switch On") { go { Windows.open(.console) } }.style("first").tooltip("Straight to BASIC")
            }
            card("second", "Game Library", "Drag in your discs, tapes and cartridges, or a whole folder of them, and they’re sorted, named and ready. With new programs to try, and a Top 25 to look out in the loft.", Art.covers()) {
                Button("Browse Games") { go { Windows.open(.library) } }.style("second")
            }
            card("third", "The Debugger", "Step forwards, or backwards, through 6502 or BASIC. Watch memory, find the sprites in it, silence a voice, patch code as it runs, and see what’s eating the frame.", Art.code()) {
                Button("Edit BASIC") { go { Windows.open(.console); Windows.open(.basic) } }
                Button("Open the Debugger") { go { Windows.open(.console); Windows.open(.debugger) } }.style("third")
            }
        }.homogeneous()
        let explore = Box(.horizontal, spacing: 12) {
            tile("network-server-symbolic", "Let an AI drive", "Connect an agent with MCP") { Windows.open(.agentSetup) }
            tile("video-display-symbolic", "Sunrise", "What the chips can do") { go { play(0) } }
            tile("application-x-firmware-symbolic", "Your own C64’s ROMs", "Free ones are built in") { Windows.open(.roms) }
            tile("starred-symbolic", "What’s new in \(WhatsNew.version)", "Everything in this version", new: WhatsNew.unseen) { Windows.open(.whatsNew) }
        }.homogeneous()
        let all = LaunchScreen.allCases
        let launch = DropDown(all.map(\.title), selected: all.firstIndex(of: LaunchScreen.preference) ?? 0) { AppSettings.store.set(all[$0].rawValue, forKey: LaunchScreen.key) }
        let footer = Box(.horizontal, spacing: 10) {
            Label("When \(App.name) opens, show", style: "dim-label")
            launch
            Spacer()
            Label("Menu ▸ Welcome to \(App.name) brings this back.", style: "dim-label")
        }
        let body = Box(.vertical, spacing: 24) { hero; cards; Label("Things to Try", style: "heading", "dim-label").xalign(0); explore; footer }.margin(top: 0, bottom: 22, start: 36, end: 36)
        let w = toolWindow("Welcome to \(App.name)", 1080, 960, header: HeaderBar(title: Label("")), ScrolledWindow(body, horizontal: GTK_POLICY_NEVER).expand())
        w.style("home")
        // (It's dark whatever the rest of the desktop is.)
        w.minimumSize(width: 900, height: 480)
        body.onDropFiles { u, _, _ in
            guard let f = u.first(where: Machine.canOpen) else { return false }
            go { m.open(f) }
            return true
        }
        // What's been chosen from here has gone in.
        let before = m.timesOn
        w.track { if m.timesOn != before { MainLoop.after(0) { w.close() } } }
        return w
    }

    private static func card(_ style: String, _ title: String, _ blurb: String, _ art: Widget, @WidgetList _ actions: () -> [Widget]) -> Widget {
        Box(.vertical, spacing: 12) {
            art.size(height: 132)
            Label(title, style: "title-2").xalign(0)
            Label(blurb, style: "dim-label").xalign(0).wrap().align(vertical: GTK_ALIGN_START).expand(vertical: true)
            Box(.vertical, spacing: 8, actions)
        }.style("home-card", style)
    }
    private static func tile(_ icon: String, _ title: String, _ detail: String, new: Bool = false, _ run: @escaping () -> Void) -> Widget {
        Button(child: Box(.horizontal, spacing: 12) {
            Icon(icon, size: 22)
            Box(.vertical, spacing: 2) { Label(title, style: "heading").xalign(0).ellipsize(); Label(detail, style: "caption", "dim-label").xalign(0).ellipsize() }.expand(horizontal: true)
            if new { Label("New", style: "new").align(vertical: GTK_ALIGN_CENTER) }
        }, run).style("explore")
    }
}

/// Something that moves, drawn so many times a second while it can be seen.
@MainActor
func moving(_ width: Int32, _ height: Int32, _ perSecond: Double, _ draw: @escaping @MainActor (Cairo, Double, Double, Double) -> Void) -> DrawingArea {
    let from = Date.now.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 3600), started = CACurrentMediaTime()
    let d = DrawingArea(width: width, height: height) { c, w, h in draw(c, w, h, from + CACurrentMediaTime() - started) }
    var last = 0.0
    d.onTick { _ in
        let t = CACurrentMediaTime()
        if t - last >= 1 / perSecond - 0.004 { last = t; d.queueDraw() }
        return true
    }
    return d.canTarget(false)
}

/// Some of the C64's keys, brown, and its function keys.
@MainActor
enum KeyStripe {
    static func make() -> Widget {
        let brown = Look.key, sand = Paint(0.72, 0.62, 0.47)
        let keys: [(String, Double, Paint)] = [("CTRL", 44, brown), ("Q", 26, brown), ("W", 26, brown), ("E", 26, brown), ("RUN\nSTOP", 34, brown), ("RETURN", 58, brown), ("f 1", 40, sand), ("f 3", 40, sand)]
        return DrawingArea(width: 330, height: 26) { c, _, h in
            var x = 0.0
            for (name, w, p) in keys {
                c.roundedRectangle(x, 0, w, h, radius: 4)
                c.shade((0, 0), (0, h), [(Paint(min(1, p.r * 1.12), min(1, p.g * 1.12), min(1, p.b * 1.12)), 1), (p, 1)])
                c.roundedRectangle(x + 0.5, 0.5, w - 1, h - 1, radius: 4); c.color(1, 1, 1, 0.18); c.stroke()
                let lines = name.components(separatedBy: "\n"), font = lines.count > 1 ? "Sans Bold 6.5px" : "Sans Bold 9px"
                c.color(1, 1, 1, 0.9)
                for (i, l) in lines.enumerated() {
                    let m = c.measure(l, font: font)
                    c.text(l, x: x + (w - m.width) / 2, y: h / 2 + (Double(i) - Double(lines.count) / 2) * m.height, font: font)
                }
                x += w + 5
            }
        }.align(horizontal: GTK_ALIGN_START).canTarget(false)
    }
}

/// A C64, really running: the demo that comes with Mac64, on a television.
@MainActor
enum LiveScreen {
    private final class Running { var host: EmulatorHost?, number: UInt64 = .max, image: PlatformImage? }
    static func make() -> Widget {
        let r = Running()
        let d = moving(394, 304, 50) { c, w, h, _ in
            c.roundedRectangle(0, 0, w, h, radius: 19)
            c.shade((0, 0), (0, h), [(Look.beige, 1), (Look.shade, 1)])
            if let p = r.host?.published.picture, p.number != r.number, let i = p.image { (r.number, r.image) = (p.number, PlatformImage(i)) }
            let (x, y, across, down) = (11.0, 11.0, w - 22, h - 22)
            c.save()
            c.roundedRectangle(x, y, across, down, radius: 12); c.clip()
            c.color(0, 0, 0); c.rectangle(x, y, across, down); c.fill()
            if let i = r.image { c.image(i, x: x, y: y, width: across, height: down) }
            c.color(0, 0, 0, 0.28)
            for n in stride(from: 0.0, to: down, by: 2) { c.rectangle(x, y + n, across, 0.7) }
            c.fill()
            c.restore()
            c.roundedRectangle(x + 0.5, y + 0.5, across - 1, down - 1, radius: 12); c.color(1, 1, 1, 0.12); c.stroke()
        }
        d.onMap {
            guard r.host == nil, let u = Included.all[0].url, let c = try? AppSettings.makeC64() else { return }
            _ = try? c.command("options", ["rewind": false])
            _ = try? c.command("open", ["path": u.path])
            r.host = EmulatorHost(c64: c, sound: false)
        }
        d.onUnmap { r.host?.shutDown(); r.host = nil }
        return d.accessibleLabel("A C64 running a demo with colour bars and a scrolling message")
    }
}

@MainActor
private enum Art {
    private static func back(_ c: Cairo, _ w: Double, _ h: Double, _ a: Paint, _ b: Paint) {
        c.roundedRectangle(0, 0, w, h, radius: 12)
        c.clip()
        c.rectangle(0, 0, w, h)
        c.shade((0, 0), (w, h), [(a, 0.42), (b, 0.08)])
    }
    /// The case, with the keyboard, on a desk: our own drawing of a wedge of beige.
    static func wedge() -> Widget {
        DrawingArea(width: 200, height: 132) { c, w, h in
            back(c, w, h, Look.beige, Look.dark)
            let (across, down) = (268.0, 92.0), x = (w - across) / 2, y = 20.0
            c.save(); c.translate(w / 2, y + down + 2); c.scale(across / 2 + 6, 10); c.circle(0, 0, radius: 1); c.color(0, 0, 0, 0.35); c.fill(); c.restore()
            c.roundedRectangle(x, y, across, down, radius: 12)
            c.shade((0, y), (0, y + down), [(Paint(0.87, 0.81, 0.7), 1), (Paint(0.68, 0.61, 0.5), 1)])
            // The vents along the back, and the light.
            c.color(0, 0, 0, 0.22)
            for i in 0..<22 { c.rectangle(x + 34 + Double(i) * 9.2, y + 7, 5, 8) }
            c.fill()
            c.color(1, 0.23, 0.19); c.rectangle(x + across - 30, y + 21, 10, 3); c.fill()
            c.color(0, 0, 0, 0.4); c.roundedRectangle(x + 14, y + 27, across - 28, 57, radius: 4); c.fill()
            for row in 0..<4 {
                let top = y + 30 + Double(row) * 10.6
                c.paint(Look.key)
                for k in 0..<16 { c.roundedRectangle(x + 19 + Double(k) * 12.3 + Double(row) * 1.5, top, 11, 9.2, radius: 2); c.fill() }
                c.color(0.72, 0.62, 0.47); c.roundedRectangle(x + across - 38, top, 18, 9.2, radius: 2); c.fill()
            }
            c.paint(Look.key); c.roundedRectangle(x + 60, y + 73, 108, 8.5, radius: 2); c.fill()
        }
    }
    /// Some covers, fanned out: the user's own, or the Classics'.
    static func covers() -> Widget {
        let l = GameLibrary.shared, mine = l.games.filter { l.cover($0) != nil }.prefix(5)
        let all: [Cover.What] = mine.count >= 5 ? mine.map { .of($0) } : [7, 2, 0, 1, 8].map { .of(Classic.all[$0]) }
        return DrawingArea(width: 200, height: 132) { c, w, h in
            back(c, w, h, Look.blue, Look.light)
            for i in [0, 4, 1, 3, 2] {
                let place = Double(i) - 2
                c.save()
                c.translate(w / 2 + place * 42, h / 2 + 56 + abs(place) * 7)
                cairo_rotate(c.context, place * 9 * .pi / 180)
                c.translate(-40, -100)
                c.color(0, 0, 0, 0.35); c.roundedRectangle(-2, 0, 84, 104, radius: 7); c.fill()
                c.roundedRectangle(0, 0, 80, 100, radius: 5)
                c.clip()
                Cover.draw(c, all[i], 80, 100)
                c.restore()
            }
        }.canTarget(false)
    }
    /// Code scrolling past a breakpoint.
    private static let lines = ["ldx #0", "wait lda $D012", "cmp bars,x", "bne wait", "lda tint,x", "sta $D020", "sta $D021", "jsr music", "inx", "cpx #16", "bne wait", "rts"]
    static func code() -> Widget {
        moving(200, 132, 4) { c, w, h, t in
            back(c, w, h, Look.orange, Paint(0.5, 0.35, 0.2))
            for row in 0..<7 {
                let i = (Int(t / 0.8) + row) % lines.count, y = h / 2 + (Double(row) - 3.5) * 18, font = "Monospace 12px"
                if row == 3 { c.paint(Look.blue); c.rectangle(0, y, w, 18); c.fill() }
                if i == 5 { c.color(1, 0.25, 0.25); c.circle(16, y + 9, radius: 4); c.fill() }
                c.color(1, 1, 1, 0.35); c.text(String(format: "%04X", 0xC000 + i * 3), x: 28, y: y + 1, font: font)
                if row == 3 { c.color(1, 1, 1) } else { c.color(1, 1, 1, 0.85) }
                c.text(lines[i], x: 72, y: y + 1, font: font)
            }
        }
    }
}
