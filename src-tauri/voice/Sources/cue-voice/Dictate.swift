// `cue-voice listen`: the mic in Cue's text boxes, with NVIDIA's Parakeet for the final text (Apple's on-device
// recognizer writes the words as you go). The same lines as Cue's own cue-listen, so Cue reads it the same way:
// {"listening": true}, {"text", "final"} as you talk, then the final text once Cue closes its stdin (or sends
// "stop"), and it exits. Problems come out as {"error"} and exit 1.
// `cue-voice listen --turns` (hands-free, #1921) also says when you pause whether you've finished (Turns).
// `--only-me` (hands-free, #1923): with a voice print saved, only what you say is sent (OnlyMe): your words come as
// {"text"} at each pause, once it's judged yours. What's heard meanwhile comes as {"live": words} (#1986), only to show:
// "" once it's judged, and someone else's never comes as {"text"}. {"unheard": true}: one steady voice keeps being
// dropped, which may be you (#2059).
import Foundation
import VoiceCore

enum Dictate {
  static func run() -> Never {
    MainActor.assumeIsolated {
      let listen = Listen()
      let args = CommandLine.arguments
      let only = args.contains("--only-me") ? OnlyMe.make() : nil
      let turns = args.contains("--turns") || only != nil ? Turns(judge: args.contains("--turns"), only: only) : nil
      listen.onWords = { t in if only != nil, let turns { turns.words(t) } else { emit(["text": t, "final": false]) } }
      if let turns { listen.onSound = turns.heard }
      // Loaded now, while you talk, so the final text doesn't wait for it; hands-free's own two small models first
      // (#2057: beside Parakeet's, 450 MB, they took over 20 s to load, and everything you said meanwhile was dropped).
      Task {
        await only?.loaded()
        await turns?.loaded()
        if Prefs.load().model != "apple", Parakeet.downloaded { try? await Parakeet.shared.prepare { _ in } }
      }
      Task {
        if let why = await listen.allowed() { emit(["error": why]); exit(1) }
        do { try listen.start() } catch { emit(["error": "Couldn't start the microphone: \(error.localizedDescription)"]); exit(1) }
        if only != nil { note("only me: listening on \(listen.mic) at \(Int(listen.rate)) Hz") }
        emit(["listening": true])
        Thread.detachNewThread {
          while let line = readLine(), line.trimmingCharacters(in: .whitespaces) != "stop" {}
          Task { @MainActor in
            // Hands-free has sent what it wanted by now and takes nothing more: gone at once, as its next listening
            // waits for this one to quit (#2057: working out a last text nobody reads held that up, 20 s and more).
            if turns != nil { listen.stop(); exit(0) }
            emit(["text": await listen.finish(wait: true), "final": true])
            exit(0)
          }
        }
      }
    }
    dispatchMain()
  }
}

/// Hands-free's end of a turn: each pause after talking is put to the Smart Turn model (VoiceCore/Turn.swift), and
/// Cue is told {"turn": {"done": true | false}} (null while the model isn't here yet: Cue waits longer then);
/// talking again after one, {"turn": {"talking": true}}. The model is downloaded the first time (about 17 MB).
/// With `only` (#1923), each pause first judges whose talking it ended: yours, and its words are sent before the turn
/// is; someone else's, and Cue hears {"turn": {"done": <your last turn's>, "other": true}}, so a TV talking over the
/// end of yours doesn't hold back what you said. `judge` false: pauses only for `only`, no turns said.
final class Turns: @unchecked Sendable {
  private let lock = NSLock()
  private var watch: TurnWatch?
  private var model: TurnModel?
  private let judge: Bool
  private let only: OnlyMe?
  /// Your last turn's verdict (`only`): what a pause after someone else's talking says.
  private var mine: Any = NSNull()
  private let queue = DispatchQueue(label: "cue-voice.turns")
  private var loading: Task<Void, Never>?
  /// A stretch is going on (`only`; the audio thread's own).
  private var going = false
  /// The live words Cue was told last, and the order they're told in: the recognizer's and a judged stretch's lines
  /// come from two threads, and an old one last would leave words standing.
  private var live = ""
  private let telling = NSLock()

  init(judge: Bool, only: OnlyMe?) {
    self.judge = judge
    self.only = only
    guard judge else { return }
    loading = Task.detached { [self] in
      await only?.loaded()   // whose voice it is comes first: one model loads at a time
      do {
        try await TurnModel.fetch()
        let m = try TurnModel(at: TurnModel.model())
        lock.withLock { model = m }
      } catch { note("end-of-turn model: \(error)") }
    }
  }

  /// Its model is loaded, or can't be.
  func loaded() async { await loading?.value }

  /// The recognizer's text so far (`only`): the words of the talking going on shown as they come (#1986).
  func words(_ t: String) {
    guard let only else { return }
    only.heard.words(t)
    tellLive()
  }

  /// Tells Cue the live words, when they changed, on the same line as `text` (the words kept so far) if there is one:
  /// checked words take the live ones' place at once.
  private func tellLive(with text: String = "") {
    guard let only else { return }
    telling.withLock {
      let now = only.heard.live
      if !text.isEmpty { emit(["text": text, "final": false, "live": now]) } else if now != live { emit(["live": now]) }
      live = now
    }
  }

  /// The mic's sound, on the audio thread.
  func heard(_ s: [Float], rate: Double) {
    let w = lock.withLock { () -> TurnWatch in
      if let watch { return watch }
      let made = TurnWatch(rate: rate)
      watch = made
      return made
    }
    let event = w.add(s)
    if let only, w.going != going {
      going.toggle()
      if going { only.heard.talkingStarted() }
    }
    switch event {
    case .none: break
    // Through the same queue as a pause's answer, so Cue never hears "talking" before the pause it follows.
    // A dropped stretch's late words go with it (`only`, #1925).
    case .talking: if judge || only != nil { queue.async { [self] in only?.heard.talkingAgain(); if judge { emit(["turn": ["talking": true]]) } } }
    case .paused(let window):
      let stretch = w.takeStretch()
      queue.async { [self] in
        if let only {
          // The recognizer's last words of it in first (it's a moment behind the sound).
          Thread.sleep(forTimeInterval: 0.25)
          guard only.judge(stretch, rate: rate) else {
            tellLive()
            // What was said goes without a word otherwise (#2059); each time, so the window shows it whenever it began.
            if only.heard.oneVoiceDropped {
              note("only me: one steady voice dropped for a while, told Cue")
              emit(["unheard": true])
            }
            if judge { emit(["turn": ["done": mine, "other": true]]) }
            return
          }
          tellLive(with: only.heard.text)
        }
        guard judge else { return }
        let m = lock.withLock { model }
        let said: [String: Any]
        if let m, let p = try? m.done(window) {
          said = ["done": p > TurnModel.threshold, "p": (Double(p) * 100).rounded() / 100]
        } else {
          said = ["done": NSNull()]
        }
        mine = said["done"] ?? NSNull()
        emit(["turn": said])
      }
    }
  }
}
