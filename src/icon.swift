import AppKit

let dir = URL(fileURLWithPath: CommandLine.arguments[1])
try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = size * scale
        let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
            bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
        let factor = CGFloat(pixels) / 1024
        NSGraphicsContext.current!.cgContext.scaleBy(x: factor, y: factor)
        let tile = NSBezierPath(roundedRect: NSRect(x: 74, y: 74, width: 876, height: 876),
                                xRadius: 202, yRadius: 202)
        NSGradient(starting: NSColor(red: 0.39, green: 0.49, blue: 1, alpha: 1),
                   ending: NSColor(red: 0.19, green: 0.25, blue: 0.80, alpha: 1))!.draw(in: tile, angle: -72)
        NSColor.white.setFill()
        for (i, h) in [260, 516, 374].enumerated() {
            NSBezierPath(roundedRect: NSRect(x: 288 + i * 174, y: 512 - h/2, width: 100, height: h),
                         xRadius: 50, yRadius: 50).fill()
        }
        let suffix = scale == 2 ? "@2x" : ""
        let name = "icon_\(size)x\(size)\(suffix).png"
        try bitmap.representation(using: .png, properties: [:])!.write(to: dir.appendingPathComponent(name))
        NSGraphicsContext.current = nil
    }
}
