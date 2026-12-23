// Hands-free with only your voice (#1925): the words of a stretch of talking that was judged yours, from that
// stretch's own sound. Apple's recognizer, running on the mic, writes down everything it hears, a TV across the room
// included, also while the TV is too quiet to be a stretch of talking at all; its words were kept by when they came,
// so a TV's sentence heard between two of yours went in with the next. Written from the stretch itself, only the sound
// that was judged yours becomes words: Parakeet when it's picked and loaded, else Apple's recognizer on that sound
// alone.
import AVFoundation
import Foundation
import Speech

enum StretchWords {
  /// What was said in `s` (mono, at `rate`): "" when nothing, nil when neither recognizer can be had here (then the
  /// mic's words are used, as before). Waits for it: call it off the main thread.
  static func of(_ s: [Float], rate: Double) -> String? {
    guard !s.isEmpty else { return "" }
    let out = Box()
    let done = DispatchSemaphore(value: 0)
    Task { @MainActor in
      out.text = await best(s, rate: rate)
      done.signal()
    }
    guard done.wait(timeout: .now() + 15) == .success else { return "" }
    return out.text
  }

  private final class Box: @unchecked Sendable { var text: String? }

  @MainActor private static func best(_ s: [Float], rate: Double) async -> String? {
    if Prefs.load().model != "apple", Parakeet.shared.ready {
      // Parakeet takes a second or more: a short phrase gets quiet after it.
      let padded = s + [Float](repeating: 0, count: max(0, Int(rate * 1.2) - s.count))
      if let t = try? await Parakeet.shared.transcribe(padded, rate: rate) { return t.trimmingCharacters(in: .whitespacesAndNewlines) }
    }
    return await apple(s, rate: rate)
  }

  /// Apple's on-device recognizer on `s` alone; nil when it isn't here or allowed.
  private static func apple(_ s: [Float], rate: Double) async -> String? {
    guard let r = SFSpeechRecognizer(locale: Locale.current) ?? SFSpeechRecognizer(locale: Locale(identifier: "en-US")),
      r.isAvailable, r.supportsOnDeviceRecognition, SFSpeechRecognizer.authorizationStatus() == .authorized,
      let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1),
      let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(s.count)), let ch = buf.floatChannelData
    else { return nil }
    buf.frameLength = AVAudioFrameCount(s.count)
    s.withUnsafeBufferPointer { ch[0].update(from: $0.baseAddress!, count: s.count) }
    let req = SFSpeechAudioBufferRecognitionRequest()
    req.requiresOnDeviceRecognition = true
    req.addsPunctuation = true
    req.shouldReportPartialResults = false
    req.append(buf)
    req.endAudio()
    return await withCheckedContinuation { (c: CheckedContinuation<String?, Never>) in
      var answered = false
      r.recognitionTask(with: req) { result, error in
        _ = r   // kept alive till it answers
        guard !answered else { return }
        if let result, result.isFinal {
          answered = true
          c.resume(returning: result.bestTranscription.formattedString)
        } else if error != nil || result == nil {
          answered = true
          c.resume(returning: "")   // nothing it could make out
        }
      }
    }
  }
}
