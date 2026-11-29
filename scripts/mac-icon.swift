// Makes the Mac app icon from the iPhone's square drawing: the drawing on Apple's macOS icon grid
// (an 824 px rounded square in a 1024 px canvas), at every size the asset catalog needs.
//
//   swift scripts/mac-icon.swift <AppIcon-1024.png of the iPhone> HIDE/AppIcon.xcassets/AppIcon.appiconset
import AppKit

// The last two: `swift file.swift` puts the interpreter's own arguments before them.
let arguments = Array(CommandLine.arguments.suffix(2))
guard arguments.count == 2, let drawing = NSImage(contentsOfFile: arguments[0]) else {
    FileHandle.standardError.write("usage: swift mac-icon.swift <square.png> <AppIcon.appiconset>\n".data(using: .utf8)!)
    exit(2)
}
let folder = URL(fileURLWithPath: arguments[1])

func icon(side: Int) -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    let scale = CGFloat(side) / 1024
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSGraphicsContext.current?.imageInterpolation = .high
    let body = NSRect(x: 100 * scale, y: 100 * scale, width: 824 * scale, height: 824 * scale)
    NSBezierPath(roundedRect: body, xRadius: 185 * scale, yRadius: 185 * scale).addClip()
    drawing.draw(in: body)
    NSGraphicsContext.restoreGraphicsState()
    return bitmap.representation(using: .png, properties: [:])!
}

var images: [String] = []
for points in [16, 32, 128, 256, 512] {
    for factor in [1, 2] {
        let name = "AppIcon-\(points)@\(factor)x.png"
        try! icon(side: points * factor).write(to: folder.appendingPathComponent(name))
        images.append("""
                {
                  "filename" : "\(name)",
                  "idiom" : "mac",
                  "scale" : "\(factor)x",
                  "size" : "\(points)x\(points)"
                }
            """)
    }
}
let contents = """
    {
      "images" : [
    \(images.joined(separator: ",\n"))
      ],
      "info" : {
        "author" : "xcode",
        "version" : 1
      }
    }

    """
try! contents.write(to: folder.appendingPathComponent("Contents.json"), atomically: true, encoding: .utf8)
