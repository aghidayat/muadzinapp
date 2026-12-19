import SwiftUI
import AppKit

// MARK: - Data

struct Prayer: Decodable {
    let name: String
    let minutes: Int   // menit sejak 00:00 WIB
    let display: String
}

struct Schedule: Decodable {
    let date: String
    let city: String
    let times: [Prayer]
}

struct Next: Equatable {
    let name: String
    let minutes: Int
    let tomorrow: Bool
}

let WIB_OFFSET = 7 * 3600
let JADWAL_PATH = "/Users/aghan/Downloads/sites/azan/jadwal.json"

/// Waktu sholat berikutnya. "Terbit" bukan waktu sholat, dilewati.
/// Kalau semua sudah lewat: Subuh besok.
func nextPrayer(_ times: [Prayer], nowMinutes: Int) -> Next? {
    let valid = times.filter { $0.name != "Terbit" }
    if let t = valid.first(where: { $0.minutes > nowMinutes }) {
        return Next(name: t.name, minutes: t.minutes, tomorrow: false)
    }
    if let subuh = valid.first(where: { $0.name == "Subuh" }) {
        return Next(name: "Subuh", minutes: subuh.minutes, tomorrow: true)
    }
    return nil
}

func wibSecondOfDay(_ date: Date) -> Int {
    let t = Int(date.timeIntervalSince1970) + WIB_OFFSET
    return ((t % 86400) + 86400) % 86400
}

let dayFmt: DateFormatter = {
    let f = DateFormatter()
    f.dateFormat = "yyyy-MM-dd"
    f.timeZone = TimeZone(secondsFromGMT: WIB_OFFSET)
    return f
}()

let prettyDayFmt: DateFormatter = {
    let f = DateFormatter()
    f.locale = Locale(identifier: "id_ID")
    f.dateFormat = "EEEE, d MMMM"
    f.timeZone = TimeZone(secondsFromGMT: WIB_OFFSET)
    return f
}()

let clockFmt: DateFormatter = {
    let f = DateFormatter()
    f.dateFormat = "HH:mm:ss"
    f.timeZone = TimeZone(secondsFromGMT: WIB_OFFSET)
    return f
}()

func secondsToNext(_ next: Next, now: Date) -> Int {
    var target = next.minutes * 60
    if next.tomorrow { target += 86400 }
    return max(0, target - wibSecondOfDay(now))
}

func countdownShort(_ secs: Int) -> String {
    if secs >= 3600 { return "\(secs / 3600)j \((secs % 3600) / 60)m" }
    if secs >= 60 { return "\(secs / 60)m \(secs % 60)d" }
    return "\(secs)d"
}

/// Teks status bar: "Maghrib 17.52 · 2j 42m".
func statusTitle(_ schedule: Schedule?, now: Date) -> String {
    guard let s = schedule,
          let next = nextPrayer(s.times, nowMinutes: wibSecondOfDay(now) / 60)
    else { return "Jadwal sholat" }
    let display = s.times.first { $0.name == next.name }?.display ?? "--"
    let when = next.tomorrow ? " bsk" : ""
    return "\(next.name)\(when) \(display) · \(countdownShort(secondsToNext(next, now: now)))"
}

// MARK: - Store

final class Store: ObservableObject {
    @Published var schedule: Schedule?
    @Published var error: String?
    private var timer: Timer?

    init() {
        load()
        // 15 dtk: cukup cepat menangkap regenerasi jadwal dan ganti hari.
        timer = Timer.scheduledTimer(withTimeInterval: 15, repeats: true) { [weak self] _ in
            self?.load()
        }
    }

    func load() {
        do {
            let data = try Data(contentsOf: URL(fileURLWithPath: JADWAL_PATH))
            schedule = try JSONDecoder().decode(Schedule.self, from: data)
            error = nil
        } catch {
            self.error = "jadwal tidak terbaca"
        }
    }
}

// MARK: - View

let gold = Color(red: 0.78, green: 0.58, blue: 0.26)

struct CardView: View {
    @ObservedObject var store: Store

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { ctx in
            content(now: ctx.date)
                .padding(16)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 22, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 22, style: .continuous)
                        .strokeBorder(Color.white.opacity(0.14), lineWidth: 1)
                )
        }
        .contextMenu {
            Button("Keluar") { NSApp.terminate(nil) }
        }
    }

    @ViewBuilder
    func content(now: Date) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 1) {
                    Text("Jadwal Sholat")
                        .font(.system(size: 15, weight: .semibold))
                    Text(dateLabel(now))
                        .font(.system(size: 10))
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Text(store.schedule?.city ?? "—")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.secondary)
            }
            .padding(.bottom, 10)

            if let s = store.schedule {
                let nowMin = wibSecondOfDay(now) / 60
                let next = nextPrayer(s.times, nowMinutes: nowMin)

                VStack(spacing: 2) {
                    ForEach(Array(s.times.enumerated()), id: \.offset) { _, p in
                        row(p, isNext: p.name == next?.name && p.name != "Terbit")
                    }
                }

                Spacer(minLength: 8)

                if s.date != dayFmt.string(from: now) {
                    Text("jadwal \(s.date) — buka app Azan")
                        .font(.system(size: 9))
                        .foregroundStyle(.orange)
                        .padding(.bottom, 4)
                }

                Rectangle()
                    .fill(Color.primary.opacity(0.12))
                    .frame(height: 1)
                    .padding(.bottom, 8)

                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Text(clockFmt.string(from: now))
                        .font(.system(size: 15, weight: .semibold, design: .rounded))
                        .monospacedDigit()
                    Text("WIB")
                        .font(.system(size: 8, weight: .medium))
                        .tracking(0.8)
                        .foregroundStyle(.secondary)
                    Spacer()
                    if let n = next {
                        Text("\(n.name)\(n.tomorrow ? " besok" : "") · \(countdownShort(secondsToNext(n, now: now))) lagi")
                            .font(.system(size: 9))
                            .foregroundStyle(gold)
                            .lineLimit(1)
                            .fixedSize()
                    }
                }
            } else {
                Text(store.error ?? "memuat…")
                    .font(.system(size: 11))
                    .foregroundStyle(.orange)
                Spacer()
            }
        }
    }

    func dateLabel(_ now: Date) -> String {
        guard let d = store.schedule?.date, let day = dayFmt.date(from: d) else {
            return prettyDayFmt.string(from: now)
        }
        return prettyDayFmt.string(from: day)
    }

    @ViewBuilder
    func row(_ p: Prayer, isNext: Bool) -> some View {
        HStack {
            Text(p.name)
                .font(.system(size: 12, weight: isNext ? .semibold : .regular))
                .foregroundStyle(isNext ? gold : Color.primary.opacity(0.75))
            Spacer()
            Text(p.display)
                .font(.system(size: 13, weight: isNext ? .bold : .regular, design: .rounded))
                .monospacedDigit()
                .foregroundStyle(isNext ? gold : Color.primary)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 5)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(isNext ? gold.opacity(0.14) : Color.clear)
        )
    }
}

// MARK: - App

final class AppDelegate: NSObject, NSApplicationDelegate, NSPopoverDelegate {
    var statusItem: NSStatusItem!
    var popover: NSPopover!
    var store: Store!
    var tick: Timer?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.accessory)
        store = Store()

        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        if let button = statusItem.button {
            button.target = self
            button.action = #selector(statusClicked)
            button.sendAction(on: [.leftMouseUp, .rightMouseUp])
            button.font = NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .medium)
        }

        popover = NSPopover()
        popover.behavior = .transient
        popover.contentSize = NSSize(width: 252, height: 312)
        popover.contentViewController = NSHostingController(rootView: CardView(store: store))

        updateTitle()
        tick = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            self?.updateTitle()
        }
    }

    func updateTitle() {
        statusItem.button?.title = statusTitle(store.schedule, now: Date())
    }

    @objc func statusClicked() {
        if NSApp.currentEvent?.type == .rightMouseUp {
            showMenu()
        } else {
            togglePopover()
        }
    }

    func togglePopover() {
        if popover.isShown {
            popover.performClose(nil)
        } else if let button = statusItem.button {
            updateTitle()
            popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
            NSApp.activate(ignoringOtherApps: true)
        }
    }

    func showMenu() {
        let menu = NSMenu()
        let quitItem = NSMenuItem(title: "Keluar", action: #selector(quit), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)
        if let button = statusItem.button {
            menu.popUp(positioning: nil, at: NSPoint(x: 0, y: button.bounds.minY - 4), in: button)
        }
    }

    @objc func quit() { NSApp.terminate(nil) }
}

// MARK: - Self-check

if CommandLine.arguments.contains("--check") {
    let times = [
        Prayer(name: "Subuh", minutes: 243, display: "04.03"),
        Prayer(name: "Terbit", minutes: 326, display: "05.26"),
        Prayer(name: "Dzuhur", minutes: 699, display: "11.39"),
        Prayer(name: "Ashar", minutes: 904, display: "15.04"),
        Prayer(name: "Maghrib", minutes: 1072, display: "17.52"),
        Prayer(name: "Isya", minutes: 1146, display: "19.06"),
    ]
    assert(nextPrayer(times, nowMinutes: 100) == Next(name: "Subuh", minutes: 243, tomorrow: false))
    assert(nextPrayer(times, nowMinutes: 243)?.name == "Dzuhur")   // tepat menit Subuh sudah lewat
    assert(nextPrayer(times, nowMinutes: 330)?.name == "Dzuhur")   // Terbit dilewati
    assert(nextPrayer(times, nowMinutes: 1000)?.name == "Isya")
    let late = nextPrayer(times, nowMinutes: 1200)
    assert(late == Next(name: "Subuh", minutes: 243, tomorrow: true))
    let date = Date(timeIntervalSince1970: 1_795_420_000)
    let secs = secondsToNext(late!, now: date)
    assert(secs > 0 && secs <= 86400)
    assert(countdownShort(90) == "1m 30d")
    assert(countdownShort(3720) == "1j 2m")

    let sched = Schedule(date: "2026-11-23", city: "Jakarta", times: times)
    let afternoon = Date(timeIntervalSince1970: 1_795_423_200)  // 23 Nov 2026, 15:40 WIB
    assert(statusTitle(sched, now: afternoon) == "Maghrib 17.52 · 2j 12m")
    let night = Date(timeIntervalSince1970: 1_795_438_800)      // 23 Nov 2026, 20:00 WIB
    assert(statusTitle(sched, now: night) == "Subuh bsk 04.03 · 8j 3m")
    print("check ok")
    exit(0)
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.run()
