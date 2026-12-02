// Sets the main display to a mode of the given size, matching points first, then pixels.
// Run inside a macOS twin by `twin style apply` (docs/CONTRACT.md T27): `swift set-resolution.swift <width> <height>`.
import CoreGraphics
import Foundation

let args = CommandLine.arguments
guard args.count == 3, let width = Int(args[1]), let height = Int(args[2]) else {
    FileHandle.standardError.write("usage: set-resolution <width> <height>\n".data(using: .utf8)!)
    exit(2)
}
let display = CGMainDisplayID()
let options = [kCGDisplayShowDuplicateLowResolutionModes: kCFBooleanTrue] as CFDictionary
let modes = (CGDisplayCopyAllDisplayModes(display, options) as? [CGDisplayMode]) ?? []
let pick = modes.first { $0.width == width && $0.height == height }
    ?? modes.first { $0.pixelWidth == width && $0.pixelHeight == height }
guard let mode = pick else {
    let sizes = Set(modes.map { "\($0.width)x\($0.height)" }).sorted().joined(separator: ", ")
    FileHandle.standardError.write("no mode \(width)x\(height); this display offers \(sizes)\n".data(using: .utf8)!)
    exit(1)
}
var config: CGDisplayConfigRef?
CGBeginDisplayConfiguration(&config)
CGConfigureDisplayWithDisplayMode(config, display, mode, nil)
let result = CGCompleteDisplayConfiguration(config, .permanently)
if result != .success {
    FileHandle.standardError.write("the display refused the mode: \(result.rawValue)\n".data(using: .utf8)!)
    exit(1)
}
