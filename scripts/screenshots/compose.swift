// Composes a Mac App Store screenshot: a capture of HIDE's window on a canvas of exactly
// 2880 × 1800 pixels, the size the Mac App Store takes for a Retina Mac (16:10), with no alpha channel.
//
//   swiftc -O -o compose scripts/screenshots/compose.swift
//   compose WINDOW.png OUT.png
//
// The window is scaled to fill the canvas as far as its margins allow, with its corners rounded as
// macOS rounds them, and a shadow, on a soft background. The capture is the window alone, as the UI
// test takes it: this Mac's screen is 1920 × 1080, so no capture of it could be 2880 × 1800. On a
// Retina Mac the capture has twice the pixels and the scale stays near 1.
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let canvas = CGSize(width: 2880, height: 1800)
// Empty space around the window, on the canvas, and the corner radius of a window in points.
let margin: CGFloat = 130
let cornerRadius: CGFloat = 10

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(1)
}

guard CommandLine.arguments.count == 3 else { fail("usage: compose WINDOW.png OUT.png") }
let input = URL(fileURLWithPath: CommandLine.arguments[1])
let output = URL(fileURLWithPath: CommandLine.arguments[2])

guard let source = CGImageSourceCreateWithURL(input as CFURL, nil),
      let window = CGImageSourceCreateImageAtIndex(source, 0, nil) else { fail("\(input.path) is not an image") }

let srgb = CGColorSpace(name: CGColorSpace.sRGB)!
guard let context = CGContext(
    data: nil, width: Int(canvas.width), height: Int(canvas.height), bitsPerComponent: 8, bytesPerRow: 0,
    space: srgb, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
) else { fail("no canvas") }
context.interpolationQuality = .high

// The background: a soft gradient, light at the top.
let colours = [
    CGColor(red: 0.90, green: 0.93, blue: 0.97, alpha: 1),
    CGColor(red: 0.74, green: 0.80, blue: 0.90, alpha: 1),
]
let gradient = CGGradient(colorsSpace: srgb, colors: colours as CFArray, locations: [0, 1])!
context.drawLinearGradient(gradient, start: CGPoint(x: 0, y: canvas.height), end: CGPoint(x: canvas.width, y: 0), options: [])

// The window, as large as the margins let it be, centred.
let available = CGSize(width: canvas.width - 2 * margin, height: canvas.height - 2 * margin)
let scale = min(available.width / CGFloat(window.width), available.height / CGFloat(window.height))
let size = CGSize(width: (CGFloat(window.width) * scale).rounded(), height: (CGFloat(window.height) * scale).rounded())
let frame = CGRect(
    x: ((canvas.width - size.width) / 2).rounded(), y: ((canvas.height - size.height) / 2).rounded(),
    width: size.width, height: size.height)
// The capture is of a window in points; the corners are those of a window at the capture's own scale.
let radius = cornerRadius * scale * (CGFloat(window.width) > 2000 ? 2 : 1)
let shape = CGPath(roundedRect: frame, cornerWidth: radius, cornerHeight: radius, transform: nil)

context.saveGState()
context.setShadow(offset: CGSize(width: 0, height: -28), blur: 70, color: CGColor(red: 0, green: 0, blue: 0.1, alpha: 0.38))
context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
context.addPath(shape)
context.fillPath()
context.restoreGState()

context.saveGState()
context.addPath(shape)
context.clip()
context.draw(window, in: frame)
context.restoreGState()

guard let image = context.makeImage(),
      let destination = CGImageDestinationCreateWithURL(output as CFURL, UTType.png.identifier as CFString, 1, nil)
else { fail("cannot write \(output.path)") }
CGImageDestinationAddImage(destination, image, nil)
guard CGImageDestinationFinalize(destination) else { fail("cannot write \(output.path)") }
