// `cue-voice enroll` (Settings → Voice → Learn my voice, #1923): you read a short line once, and your voice print is
// kept on this Mac (VoiceCore/Speaker.swift, voiceprint.json in Cue's data folder) for hands-free's --only-me. Its
// lines: {"status": "loading"} while the speaker model downloads and loads (about 29 MB, the first time), {"status":
// "room"} while it checks nobody's talking already (#1988, VoiceCore/Learning.swift), {"status": "talking"} when someone
// is and it waits for quiet (#2059), then
// {"listening": true, "seconds": 8} with the mic on, {"level": 0–1} as you talk, and {"enrolled": true} (exit 0) or
// {"error"} (exit 1). Cue closing its stdin cancels it: nothing is saved.
import Foundation
import VoiceCore

enum Learn {
  static let seconds = 8.0

  static func run() -> Never {
    // Cue gone, or Cancel: stop, nothing saved.
    Thread.detachNewThread {
      while readLine() != nil {}
      exit(0)
    }
    MainActor.assumeIsolated {
      Task {
        emit(["status": "loading"])
        let model: SpeakerModel
        do {
          try await SpeakerModel.fetch()
          model = try SpeakerModel()
        } catch { fail("Couldn't get the voice model: \(error)") }
        let listen = Listen()
        if let why = await listen.allowed() { fail(why) }
        let heard = Kept()
        listen.onSound = { s, _ in heard.add(s) }
        var lastLevel = Date.distantPast
        listen.onLevel = { l in
          guard Date().timeIntervalSince(lastLevel) > 0.1 else { return }
          lastLevel = Date()
          emit(["level": (Double(l) * 100).rounded() / 100])
        }
        do { try listen.start() } catch { fail("Couldn't start the microphone: \(error.localizedDescription)") }
        note("learning a voice on \(listen.mic) at \(Int(listen.rate)) Hz")
        // A TV on already would be learned with you, or instead of you (#1988).
        emit(["status": "room"])
        let before = await quietRoom(heard, rate: listen.rate)
        emit(["listening": true, "seconds": seconds])
        try? await Task.sleep(for: .seconds(seconds))
        listen.cancel()
        let rate = listen.rate
        let talking = TurnWatch.talking(in: Array(heard.all().dropFirst(before.count)), rate: rate)
        let print: Voiceprint, alike: Float
        do {
          switch try Learning.learn(talking, rate: rate, by: model.print) {
          case .learned(let p, let a): (print, alike) = (p, a)
          case .short:
            note("learning stopped: only \(tenth(Double(talking.count) / rate))s of talking in the reading, needs \(Voiceprint.enough)s")
            fail("Didn't hear enough of you. Try again, reading the whole line a little closer to the mic.")
          case .mixed(let a):
            note("learning refused: more than one voice (\(a)) in \(Double(talking.count) / rate)s of talking")
            fail("That didn't sound like one clear voice. Turn off a TV or anything else talking, then try again.")
          }
        } catch { fail("Couldn't learn your voice: \(error)") }
        do { try print.save() } catch { fail("Couldn't save your voice print: \(error.localizedDescription)") }
        note("learned a voice print from \(Double(talking.count) / rate)s of talking on \(listen.mic), its pieces alike to \(alike)")
        emit(["enrolled": true])
        exit(0)
      }
    }
    dispatchMain()
  }

  /// Waits for the room to be quiet, and gives all the sound up to then; ends the learning when it never is. The voice
  /// log says what it heard, in numbers.
  private static func quietRoom(_ heard: Kept, rate: Double) async -> [Float] {
    var waiting = false
    let from = Date()
    while true {
      try? await Task.sleep(for: .milliseconds(200))
      let s = heard.all()
      let last = Array(s.suffix(Int(rate * (Learning.starting + Learning.room))))
      // The mic gave nothing at all: said so, not waited for forever.
      if s.isEmpty, Date().timeIntervalSince(from) > Learning.patience {
        note("learning stopped: no sound from the microphone")
        fail("Heard nothing from the microphone. Check which one is picked in System Settings → Sound → Input, then try again.")
      }
      switch Learning.room(s, rate: rate) {
      case .listening: continue
      case .quiet:
        note("learning: the room was quiet after \(tenth(Double(s.count) / rate))s (\(Learning.roomNote(last, rate: rate)))")
        return s
      case .talking:
        guard !waiting else { continue }
        waiting = true
        note("learning waits: talking before the line was read (\(Learning.roomNote(last, rate: rate)))")
        emit(["status": "talking"])
      case .neverQuiet:
        note("learning stopped: talking all through the \(Int(Learning.patience))s before the line was read (\(Learning.roomNote(last, rate: rate)))")
        fail("Something kept talking, so your voice wasn't learned. Turn off a TV or anything else talking, then try again and stay quiet until the line shows.")
      }
    }
  }

  static func fail(_ why: String) -> Never {
    emit(["error": why])
    exit(1)
  }
}
