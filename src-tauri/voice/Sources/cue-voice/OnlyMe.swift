// `cue-voice listen --only-me` (hands-free, #1923): only what you say reaches Cue. At each pause the stretch of
// talking before it is put to the speaker model (VoiceCore/Speaker.swift) against your voice print, and only when it's
// you are its words, written from that stretch's own sound (StretchWords, #1925), sent (VoiceCore/YourWords).
// A TV or someone else in the room is dropped. No voice print saved: everything is kept, as before.
import Foundation
import VoiceCore

final class OnlyMe: @unchecked Sendable {
  /// Each stretch waits for the model (a moment at the start), so none is kept before it can be judged, and a kept
  /// one's words are written from its own sound, so a TV heard between your stretches never comes with them (#1925).
  let heard = YourWords(waiting: true, writeDown: StretchWords.of)

  private let loading: Task<Void, Never>

  /// Its model is loaded, or can't be.
  func loaded() async { await loading.value }

  /// Nil when no voice print is saved.
  static func make() -> OnlyMe? { Voiceprint.load().map(OnlyMe.init) }

  /// A model that can't be had keeps every stretch, as with no voice print (and says why in the voice log).
  private init(_ you: Voiceprint) {
    loading = Task.detached { [heard] in
      let from = Date()
      do {
        try await SpeakerModel.fetch()
        let m = try SpeakerModel()
        heard.use(OnlyYou(you, print: m.print))
        note("only me: voice model ready after \((Date().timeIntervalSince(from) * 10).rounded() / 10)s")
      } catch {
        note("voice model: \(error)")
        heard.use(nil)
      }
    }
  }

  /// A stretch of talking ended (`stretch`, mono at `rate`): true when it was yours, and its words kept.
  func judge(_ stretch: [Float], rate: Double) -> Bool {
    let v = heard.judge(stretch, rate: rate)
    // The mic stopped with nobody talking: no stretch, so no words kept, and no line that reads as one let in (#1988).
    if stretch.isEmpty { return true }
    // Each one in the voice log, kept or dropped and why, with its length, score and level (never its words): what to
    // look at when something got through, or didn't.
    let secs = Double(stretch.count) / rate
    note("only me: \(tenth(secs))s \(OnlyYou.why(v, seconds: secs, ready: heard.ready)), \(Int(TurnWatch.level(stretch))) dB at \(Int(rate)) Hz")
    if case .dropped = v { return false }
    return true
  }
}
