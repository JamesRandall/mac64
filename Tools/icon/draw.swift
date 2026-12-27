// Draws the app icon's layers:  swiftc Tools/icon/draw.swift -o build/draw-icon && build/draw-icon
// With a folder, it makes a whole icon there as an .iconset too, for when actool can’t.
// (Apps/Mac64/Resources/AppIcon.icon/icon.json puts them together.)
import AppKit

let out = URL(fileURLWithPath: "Apps/Mac64/Resources/AppIcon.icon/Assets")
let size = 1024.0
var layers: [String: CGImage] = [:]
func layer(_ name: String, _ draw: (CGContext) -> Void) {
    let c = CGContext(data: nil, width: Int(size), height: Int(size), bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    draw(c)
    layers[name] = c.makeImage()!
    try! NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!.write(to: out.appendingPathComponent(name + ".png"))
}
func colour(_ r: Double, _ g: Double, _ b: Double, _ a: Double = 1) -> CGColor { CGColor(srgbRed: r, green: g, blue: b, alpha: a) }
func box(_ c: CGContext, _ x: Double, _ y: Double, _ w: Double, _ h: Double, _ r: Double, _ k: CGColor) {
    c.addPath(CGPath(roundedRect: CGRect(x: x, y: y, width: w, height: h), cornerWidth: r, cornerHeight: r, transform: nil))
    c.setFillColor(k); c.fillPath()
}
func gradient(_ c: CGContext, _ x: Double, _ y: Double, _ w: Double, _ h: Double, _ r: Double, _ top: CGColor, _ bottom: CGColor) {
    c.saveGState()
    c.addPath(CGPath(roundedRect: CGRect(x: x, y: y, width: w, height: h), cornerWidth: r, cornerHeight: r, transform: nil)); c.clip()
    c.drawLinearGradient(CGGradient(colorsSpace: nil, colors: [top, bottom] as CFArray, locations: nil)!, start: CGPoint(x: 0, y: y + h), end: CGPoint(x: 0, y: y), options: [])
    c.restoreGState()
}

// A television, showing light blue on blue, made of pixels.
layer("screen") { c in
    gradient(c, 152, 372, 720, 540, 70, colour(0.36, 0.27, 0.2), colour(0.17, 0.12, 0.09))
    box(c, 196, 416, 632, 452, 44, colour(0.53, 0.48, 0.87))
    box(c, 252, 466, 520, 352, 0, colour(0.25, 0.2, 0.6))
    let light = colour(0.62, 0.58, 0.96), p = 22.0
    // “64”, in our own characters, and the cursor.
    let six = ["00111100", "01100110", "11000000", "11111100", "11000110", "11000110", "01111100"], four = ["00011100", "00111100", "01101100", "11001100", "11111110", "00001100", "00001100"]
    for (n, g) in [six, four].enumerated() {
        for (y, row) in g.enumerated() { for (x, b) in row.enumerated() where b == "1" { box(c, 296 + (Double(n) * 8 + Double(x)) * p, 752 - Double(y) * p * 1.3, p + 0.5, p * 1.3 + 0.5, 0, light) } }
    }
    box(c, 664, 580, p * 3, p * 4 * 1.3, 0, light)
}

// The keyboard: a wedge of beige, with brown keys and four for the functions.
layer("keys") { c in
    gradient(c, 84, 118, 856, 330, 70, colour(0.93, 0.88, 0.78), colour(0.71, 0.64, 0.53))
    for i in 0..<18 { box(c, 150 + Double(i) * 34, 410, 20, 18, 4, colour(0.45, 0.39, 0.31)) }
    box(c, 822, 413, 44, 12, 5, colour(0.95, 0.16, 0.12))
    box(c, 122, 150, 780, 240, 22, colour(0.36, 0.3, 0.24))
    let brown = (0.33, 0.23, 0.17), tan = (0.78, 0.66, 0.5)
    func key(_ x: Double, _ y: Double, _ w: Double, _ k: (Double, Double, Double) = (0.33, 0.23, 0.17)) {
        box(c, x, y - 6, w, 62, 11, colour(k.0 * 0.45, k.1 * 0.45, k.2 * 0.45))
        gradient(c, x, y, w, 58, 11, colour(min(1, k.0 * 1.3 + 0.05), min(1, k.1 * 1.3 + 0.05), min(1, k.2 * 1.3 + 0.05)), colour(k.0, k.1, k.2))
    }
    for i in 0..<8 { key(140 + Double(i) * 74, 316, 64, brown) }
    key(140, 242, 90); for i in 0..<6 { key(240 + Double(i) * 74, 242, 64) }; key(684, 242, 44)
    key(140, 168, 64); key(214, 168, 440); key(664, 168, 64)
    for y in [316.0, 242, 168] { key(760, y, 124, tan) }
}

if CommandLine.arguments.count > 1 {
    let set = URL(fileURLWithPath: CommandLine.arguments[1])
    try! FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
    for (points, scale) in [(16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2), (512, 1), (512, 2)] {
        let n = points * scale
        let c = CGContext(data: nil, width: n, height: n, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        c.interpolationQuality = .high
        c.scaleBy(x: Double(n) / size, y: Double(n) / size)
        // Apple's shape: 824 across, in the middle of 1024.
        let shape = CGPath(roundedRect: CGRect(x: 100, y: 100, width: 824, height: 824), cornerWidth: 186, cornerHeight: 186, transform: nil)
        c.saveGState()
        c.setShadow(offset: CGSize(width: 0, height: -10 * Double(n) / size), blur: 24 * Double(n) / size, color: colour(0, 0, 0, 0.35))
        c.addPath(shape); c.setFillColor(colour(0.5, 0.46, 0.84)); c.fillPath()
        c.restoreGState()
        c.saveGState()
        c.addPath(shape); c.clip()
        gradient(c, 100, 100, 824, 824, 0, colour(0.64, 0.62, 0.95), colour(0.3, 0.26, 0.64))
        c.setShadow(offset: CGSize(width: 0, height: -8 * Double(n) / size), blur: 20 * Double(n) / size, color: colour(0, 0, 0, 0.5))
        for l in ["screen", "keys"] { c.draw(layers[l]!, in: CGRect(x: 100, y: 100, width: 824, height: 824)) }
        c.restoreGState()
        try! NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!
            .write(to: set.appendingPathComponent("icon_\(points)x\(points)\(scale == 2 ? "@2x" : "").png"))
    }
}
