// Makes an H.264 mp4 from the frames a recording kept (scripts/site-videos/record.spec.mjs): `frames.txt` in the frames
// folder lists one frame a line, "<file> <seconds since the start>", and each frame shows until the next one's time.
// Usage: swift scripts/site-videos/encode.swift <frames folder> <out.mp4> [fps=30] [bits per second=900000]
import AVFoundation
import CoreGraphics
import Foundation
import ImageIO

let args = CommandLine.arguments
guard args.count >= 3 else { fatalError("usage: encode.swift <frames folder> <out.mp4> [fps] [bps]") }
let dir = URL(fileURLWithPath: args[1])
let out = URL(fileURLWithPath: args[2])
let fps = args.count > 3 ? Int32(args[3])! : 30
let bps = args.count > 4 ? Int(args[4])! : 900_000

let list = try String(contentsOf: dir.appendingPathComponent("frames.txt"), encoding: .utf8)
let frames: [(URL, Double)] = list.split(separator: "\n").compactMap { line in
  let p = line.split(separator: " ")
  guard p.count == 2, let t = Double(p[1]) else { return nil }
  return (dir.appendingPathComponent(String(p[0])), t)
}
guard let first = frames.first, let end = frames.last?.1 else { fatalError("no frames") }

func image(_ url: URL) -> CGImage {
  guard let src = CGImageSourceCreateWithURL(url as CFURL, nil), let img = CGImageSourceCreateImageAtIndex(src, 0, nil) else {
    fatalError("can't read \(url.path)")
  }
  return img
}
let size = image(first.0)
let w = size.width - size.width % 2, h = size.height - size.height % 2

try? FileManager.default.removeItem(at: out)
let writer = try AVAssetWriter(outputURL: out, fileType: .mp4)
let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
  AVVideoCodecKey: AVVideoCodecType.h264,
  AVVideoWidthKey: w,
  AVVideoHeightKey: h,
  AVVideoCompressionPropertiesKey: [
    AVVideoAverageBitRateKey: bps,
    AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel,
    AVVideoMaxKeyFrameIntervalKey: Int(fps) * 4,
  ],
])
input.expectsMediaDataInRealTime = false
let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
  kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA, kCVPixelBufferWidthKey as String: w, kCVPixelBufferHeightKey as String: h,
])
writer.add(input)
writer.movieFragmentInterval = .invalid
writer.shouldOptimizeForNetworkUse = true
writer.startWriting()
writer.startSession(atSourceTime: .zero)

func buffer(_ img: CGImage) -> CVPixelBuffer {
  var pb: CVPixelBuffer?
  CVPixelBufferPoolCreatePixelBuffer(nil, adaptor.pixelBufferPool!, &pb)
  let b = pb!
  CVPixelBufferLockBaseAddress(b, [])
  let ctx = CGContext(data: CVPixelBufferGetBaseAddress(b), width: w, height: h, bitsPerComponent: 8, bytesPerRow: CVPixelBufferGetBytesPerRow(b),
                      space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
  ctx.draw(img, in: CGRect(x: 0, y: 0, width: img.width, height: img.height).offsetBy(dx: 0, dy: CGFloat(h - img.height)))
  CVPixelBufferUnlockBaseAddress(b, [])
  return b
}

// One frame every 1/fps s, each the last frame kept at or before that time; a frame is only drawn when it changes.
let count = Int((end + 1.0) * Double(fps))
var at = 0, shown = -1
var last: CVPixelBuffer?
for n in 0..<count {
  let t = Double(n) / Double(fps)
  while at + 1 < frames.count && frames[at + 1].1 <= t { at += 1 }
  if at != shown { last = buffer(image(frames[at].0)); shown = at }
  while !input.isReadyForMoreMediaData { Thread.sleep(forTimeInterval: 0.005) }
  adaptor.append(last!, withPresentationTime: CMTime(value: CMTimeValue(n), timescale: fps))
}
input.markAsFinished()
let done = DispatchSemaphore(value: 0)
writer.finishWriting { done.signal() }
done.wait()
if writer.status != .completed { fatalError("writing failed: \(String(describing: writer.error))") }
print("\(out.path): \(count) frames, \(w)x\(h), \(String(format: "%.1f", Double(count) / Double(fps))) s")
