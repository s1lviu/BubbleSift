import AppKit

let path = URL(fileURLWithPath: CommandLine.arguments[1])
for size in [16, 32, 128, 256, 512] {
  for scale in [1, 2] {
    let w = size * scale
    let image = NSBitmapImageRep(
      bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: w, bitsPerSample: 8,
      samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
      bytesPerRow: 0, bitsPerPixel: 0)!
    let context = NSGraphicsContext(bitmapImageRep: image)!
    NSGraphicsContext.current = context
    context.cgContext.scaleBy(x: CGFloat(w) / 100, y: CGFloat(w) / 100)
    let tile = NSBezierPath(
      roundedRect: NSRect(x: 7, y: 7, width: 86, height: 86), xRadius: 21, yRadius: 21)
    NSGradient(
      starting: NSColor(srgbRed: 0.03, green: 0.27, blue: 0.29, alpha: 1),
      ending: NSColor(srgbRed: 0.05, green: 0.72, blue: 0.55, alpha: 1))!.draw(in: tile, angle: 72)
    NSColor.white.setFill()
    NSBezierPath(roundedRect: NSRect(x: 20, y: 31, width: 60, height: 42), xRadius: 16, yRadius: 16)
      .fill()
    let tail = NSBezierPath()
    tail.move(to: NSPoint(x: 34, y: 37))
    tail.line(to: NSPoint(x: 29, y: 21))
    tail.line(to: NSPoint(x: 50, y: 35))
    tail.close()
    tail.fill()
    NSColor(srgbRed: 0.03, green: 0.43, blue: 0.36, alpha: 1).setFill()
    for (i, width) in [36, 25, 15].enumerated() {
      NSBezierPath(
        roundedRect: NSRect(x: 32, y: 60 - i * 10, width: width, height: 5), xRadius: 2.5,
        yRadius: 2.5
      ).fill()
    }
    let name = "icon_\(size)x\(size)" + (scale == 2 ? "@2x" : "") + ".png"
    NSGraphicsContext.current = nil
    try image.representation(using: .png, properties: [:])!.write(
      to: path.appendingPathComponent(name))
  }
}
