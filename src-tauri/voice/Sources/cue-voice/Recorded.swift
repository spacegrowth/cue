// Recorded speech in place of the microphone, for the tests only (tests/ui/specs/desk-handsfree-recorded.spec.mjs, #2057):
// CUE_VOICE_SOUND names a sound file, and `cue-voice listen` hears it as the mic gives it (1024 samples at a time, at
// the pace it was spoken), then a quiet room till it's stopped. Never set by Cue itself. No microphone, and nothing
// asked of the Mac's permissions: Apple's recognizer isn't used, so the words are Parakeet's (Only my voice).
import AVFoundation
import Foundation

enum Recorded {
  struct Sound: Sendable { var samples: [Float], rate: Double }

  static var file: String? { ProcessInfo.processInfo.environment["CUE_VOICE_SOUND"].flatMap { $0.isEmpty ? nil : $0 } }

  static func load(_ path: String) throws -> Sound {
    let f = try AVAudioFile(forReading: URL(fileURLWithPath: path))
    guard let buf = AVAudioPCMBuffer(pcmFormat: f.processingFormat, frameCapacity: AVAudioFrameCount(f.length)) else { throw CocoaError(.fileReadCorruptFile) }
    try f.read(into: buf)
    guard let ch = buf.floatChannelData?[0] else { throw CocoaError(.fileReadCorruptFile) }
    return Sound(samples: Array(UnsafeBufferPointer(start: ch, count: Int(buf.frameLength))), rate: f.processingFormat.sampleRate)
  }

  /// `sound`, then a room's hiss (about -60 dB) for as long as the helper runs.
  static func play(_ sound: Sound, to heard: ([Float]) -> Void) {
    let n = 1024, start = Date()
    var at = 0
    while true {
      let s = (at..<at + n).map { ($0 < sound.samples.count ? sound.samples[$0] : 0) + Float.random(in: -0.0015...0.0015) }
      heard(s)
      at += n
      Thread.sleep(until: start.addingTimeInterval(Double(at) / sound.rate))
    }
  }
}
