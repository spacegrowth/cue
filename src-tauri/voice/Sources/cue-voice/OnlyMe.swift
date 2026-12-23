// `cue-voice listen --only-me` (hands-free, #1923): only what you say reaches Cue. The recognizer's words are held
// back until the pause after them; then the stretch of talking they came in is put to the speaker model
// (VoiceCore/Speaker.swift) against your voice print, and its words are sent only when it's you (VoiceCore/YourWords).
// A TV or someone else in the room is dropped. No voice print saved: everything is kept, as before.
import Foundation
import VoiceCore

final class OnlyMe: @unchecked Sendable {
  let heard = YourWords()

  /// Nil when no voice print is saved.
  static func make() -> OnlyMe? { Voiceprint.load().map(OnlyMe.init) }

  /// Until the model is loaded (a moment at the start), every stretch is kept.
  private init(_ you: Voiceprint) {
    Task.detached { [heard] in
      do {
        try await SpeakerModel.fetch()
        let m = try SpeakerModel()
        heard.use(OnlyYou(you, print: m.print))
      } catch { note("voice model: \(error)") }
    }
  }

  /// A stretch of talking ended (`stretch`, mono at `rate`): true when it was yours, and its words kept.
  func judge(_ stretch: [Float], rate: Double) -> Bool {
    let v = heard.judge(stretch, rate: rate)
    if case .dropped = v { note("only me: dropped \((Double(stretch.count) / rate * 10).rounded() / 10)s, \(v)"); return false }
    return true
  }

  /// What was said, at the end: Parakeet's text of only your talking when it's picked and ready, else the words kept.
  @MainActor func final() async -> String {
    let (audio, rate) = heard.talking
    if Prefs.load().model != "apple", Parakeet.shared.ready, !audio.isEmpty,
      let t = try? await Parakeet.shared.transcribe(audio, rate: rate), !t.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
      return t
    }
    return heard.text
  }
}
