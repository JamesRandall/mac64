import CC64
import Foundation

public struct C64Error: LocalizedError, Sendable {
    public let message: String
    public init(_ message: String) { self.message = message }
    public var errorDescription: String? { message }
}

public struct Picture: Sendable {
    public static let width = Int(C64_WIDTH), height = Int(C64_HEIGHT)
    /// RGBA, a byte each.
    public var pixels = [UInt32](repeating: 0xFF00_0000, count: width * height)
    public var number: UInt64 = 0
    public var isNTSC = false
    /// The lines a television shows.
    public var rows: Range<Int> { isNTSC ? 15..<255 : 0..<Self.height }
    /// Its shape there. A pixel's a little narrower than it's tall in PAL, and a good deal in NTSC.
    public var aspect: Double { Double(Self.width) * (isNTSC ? 0.75 : 0.9365) / Double(rows.count) }
    public init() {}
}

/// What's held down: the keyboard's eight lines of eight, two joysticks and RESTORE (a bit set is a key down), then the paddles.
public struct Keys: Sendable, Equatable {
    public var rows = [UInt8](repeating: 0, count: 12) + [255, 255, 255, 255]
    public init() {}
    public init(_ codes: some Sequence<UInt8>) { for c in codes { press(c) } }
    /// A key's code is its row times 16, and its bit.
    public mutating func press(_ code: UInt8) { rows[Int(code >> 4)] |= 1 << (code & 7) }
    public func union(_ o: Keys) -> Keys { var k = self; for i in 0..<12 { k.rows[i] |= o.rows[i] }; for i in 12..<16 { k.rows[i] = min(k.rows[i], o.rows[i]) }; return k }
    /// What the SID reads of whatever's plugged into a port: a pair of paddles, or a mouse.
    public mutating func setPaddles(port: Int, x: UInt8, y: UInt8) { rows[10 + port * 2] = x; rows[11 + port * 2] = y }

    /// Every key's name and code, as the core has them.
    public static let named: [(name: String, code: UInt8)] = ((try? C64.command("keys")) as? [[String: Any]] ?? []).map { ($0["name"] as? String ?? "", UInt8($0["code"] as? Int ?? 0)) }
    private static let byName = Dictionary(named.map { ($0.name.lowercased(), $0.code) }, uniquingKeysWith: { a, _ in a })
    public static func code(_ name: String) -> UInt8? { byName[name.lowercased()] }

    public struct Stroke: Sendable { public let code: UInt8, shift: Bool }
    private static let characters: [Character: Stroke] = {
        let all = (32..<127).map { Character(UnicodeScalar($0)) } + ["£"]
        let l = (try? C64.command("character", ["text": String(all)])) as? [Any] ?? []
        var d: [Character: Stroke] = [:]
        for (c, s) in zip(all, l) {
            guard let s = s as? [String: Any], let code = s["code"] as? Int else { continue }
            d[c] = Stroke(code: UInt8(code), shift: s["shift"] is Int)
        }
        return d
    }()
    /// The keys that type a character.
    public static func stroke(_ c: Character) -> Stroke? { characters[c] }
}

public struct Lights: OptionSet, Sendable, Hashable {
    public let rawValue: UInt32
    public init(rawValue: UInt32) { self.rawValue = rawValue }
    public static let tape = Lights(rawValue: 1), recording = Lights(rawValue: 2), drive8 = Lights(rawValue: 4), drive9 = Lights(rawValue: 8)
    public static let writing = Lights(rawValue: 16), typing = Lights(rawValue: 32), discMotor = Lights(rawValue: 64), loading = Lights(rawValue: 128)
}

/// A C64: the Rust core's session. Not thread-safe: use it from one thread at a time.
public final class C64: @unchecked Sendable {
    public enum Stop: Int32 { case ran, frame, debugger }
    public static let thumbnailSize = (width: Int(C64_THUMB_WIDTH), height: Int(C64_THUMB_HEIGHT))

    private let s: OpaquePointer

    /// BASIC, the KERNAL and the characters: 20K.
    public init(roms: Data) throws {
        var error: UnsafeMutablePointer<CChar>?
        let made = roms.withUnsafeBytes { c64_new($0.bindMemory(to: UInt8.self).baseAddress, $0.count, &error) }
        guard let made else { throw C64Error(Self.take(error) ?? "The C64 couldn’t start.") }
        s = made
    }

    deinit { c64_free(s) }

    private static func take(_ p: UnsafeMutablePointer<CChar>?) -> String? {
        guard let p else { return nil }
        defer { c64_string_free(p) }
        return String(cString: p)
    }

    public func run(cycles: UInt64) -> Stop { Stop(rawValue: c64_run(s, cycles)) ?? .ran }
    public var now: UInt64 { c64_now(s) }
    /// Cycles a second, and in a frame: PAL's and NTSC's are different.
    public var hz: Double { Double(c64_hz(s)) }
    public var frameCycles: UInt64 { UInt64(c64_frame_cycles(s)) }

    public func picture() -> Picture {
        var p = Picture()
        p.isNTSC = hz > 1_000_000
        if let px = c64_frame(s, &p.number) { p.pixels = Array(UnsafeBufferPointer(start: px, count: Picture.width * Picture.height)) }
        return p
    }

    public func takeAudio(_ buffer: inout [Int16]) -> Int {
        buffer.withUnsafeMutableBufferPointer { c64_audio(s, $0.baseAddress!, $0.count) }
    }
    /// How loud each voice has been since last asked, 0 to 1.
    public func levels() -> [Float] {
        var l: [Float] = [0, 0, 0]
        c64_levels(s, &l)
        return l
    }

    public func input(_ k: Keys) { c64_keys(s, k.rows) }
    public var lights: Lights { Lights(rawValue: c64_lights(s)) }
    /// Goes up when a disc's written to; 2 is the cartridge.
    public func discWrites(_ drive: Int) -> UInt64 { c64_disc_writes(s, UInt32(drive)) }
    public var printed: UInt64 { c64_printed(s) }
    public var screenText: String { Self.take(c64_screen_text(s)) ?? "" }

    // MARK: Commands

    private static func command(_ s: OpaquePointer?, _ name: String, _ arguments: [String: Any]) throws -> Any {
        let json = try JSONSerialization.data(withJSONObject: arguments)
        let reply = take(c64_command(s, name, String(decoding: json, as: UTF8.self))) ?? "{}"
        let r = try JSONSerialization.jsonObject(with: Data(reply.utf8)) as? [String: Any] ?? [:]
        if let e = r["error"] as? String { throw C64Error(e) }
        return r["ok"] ?? NSNull()
    }

    @discardableResult
    public func command(_ name: String, _ arguments: [String: Any] = [:]) throws -> Any { try Self.command(s, name, arguments) }
    public func object(_ name: String, _ arguments: [String: Any] = [:]) -> [String: Any] {
        (try? command(name, arguments)) as? [String: Any] ?? [:]
    }
    public func list(_ name: String, _ arguments: [String: Any] = [:]) -> [[String: Any]] {
        (try? command(name, arguments)) as? [[String: Any]] ?? []
    }
    /// The few commands that don't need a machine: "look", "new_disc", "extract", "add", "rom", "keys", "character", "colours".
    @discardableResult
    public static func command(_ name: String, _ arguments: [String: Any] = [:]) throws -> Any { try command(nil, name, arguments) }

    /// 0 to FFFF is memory as the CPU sees it; from 10000 it's all the RAM, 20000 the colours, 21000 the characters, 22000 BASIC, 24000 the KERNAL, and from 80000 the memory expansion.
    public func peek(_ address: UInt32, _ count: Int) -> [UInt8] {
        var b = [UInt8](repeating: 0, count: count)
        c64_peek(s, address, &b, count)
        return b
    }
    @discardableResult
    public func poke(_ address: UInt32, _ bytes: [UInt8]) -> Bool { c64_poke(s, address, bytes, bytes.count) }

    // MARK: States

    public func saveState() -> Data {
        var n = 0
        guard let p = c64_save_state(s, &n) else { return Data() }
        defer { c64_bytes_free(p, n) }
        return Data(bytes: p, count: n)
    }
    public func loadState(_ d: Data) throws {
        let e = d.withUnsafeBytes { c64_load_state(s, $0.bindMemory(to: UInt8.self).baseAddress!, $0.count) }
        if let e = Self.take(e) { throw C64Error(e) }
    }

    public func thumbnail(_ index: Int) -> (at: UInt64, pixels: [UInt32]) {
        var p = [UInt32](repeating: 0, count: Self.thumbnailSize.width * Self.thumbnailSize.height)
        return (c64_thumbnail(s, index, &p), p)
    }
}

/// The C64's sixteen colours.
public struct Ink: Sendable, Identifiable {
    public let id: Int, name: String, rgb: UInt32
    public static let all: [Ink] = ((try? C64.command("colours")) as? [[String: Any]] ?? []).map {
        Ink(id: $0["number"] as? Int ?? 0, name: $0["name"] as? String ?? "", rgb: UInt32($0["rgb"] as? Int ?? 0))
    }
}
