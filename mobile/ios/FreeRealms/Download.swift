import Network
import UIKit

/// The game's files that the app downloads itself: private to the app and left out of backups,
/// because they can be downloaded again.
final class Download {
    fileprivate let fetch: OpaquePointer
    /// Holds the downloads and is itself no game folder.
    let root: URL

    init?() {
        var folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("game", isDirectory: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try folder.setResourceValues(values)
        } catch { return nil }
        guard let fetch = fr_fetch_new(folder.path) else { return nil }
        self.fetch = fetch
        root = folder
    }

    deinit { fr_fetch_end(fetch) }

    /// What this version of the app plays with, once it is all there.
    var current: URL? { folder(older: false) }
    /// Only an earlier version's files are here. The server in this app is newer than they are, so it
    /// must not open the player's world with them, unless `olderPlays` says so.
    var outdated: Bool { current == nil && folder(older: true) != nil }
    /// Whether they do for playing all the same, because only the patch number of their release differs.
    fileprivate var olderPlays: Bool { fr_fetch_older_plays(fetch) }
    fileprivate var status: FRFetchStatus { fr_fetch_status(fetch) }
    /// Which host failed and how, for whoever helps the player.
    fileprivate var reason: String? { fr_fetch_reason(fetch).map { String(cString: $0) } }

    /// What the player's own folder lacks, in a sentence, unless the player has said to play without it.
    func lacks(_ own: URL) -> String? {
        let lacks = fr_fetch_lacks(fetch, own.path).map { String(cString: $0) }
        return lacks == UserDefaults.standard.string(forKey: Self.withoutKey) ? nil : lacks
    }

    /// Whether the player's own folder lacks something and is of another release: then it is left alone.
    func foreign(_ own: URL) -> Bool { fr_fetch_foreign(fetch, own.path) }

    private static let withoutKey = "playWithout"

    fileprivate func playWithout(_ lacks: String) { UserDefaults.standard.set(lacks, forKey: Self.withoutKey) }

    /// Remove what the current files have replaced. Nothing may be reading it any more.
    func tidy() { fr_fetch_tidy(fetch) }

    /// Give up on the update for now: the older files, whole again, or nil if they are not for playing.
    fileprivate func goBack() -> URL? {
        fr_fetch_go_back(fetch).map { URL(fileURLWithPath: String(cString: $0), isDirectory: true) }
    }

    fileprivate func folder(older: Bool) -> URL? {
        fr_fetch_folder(fetch, older).map { URL(fileURLWithPath: String(cString: $0), isDirectory: true) }
    }
}

/// Says how big the download is, asks before mobile data, and shows how it goes, before pictures of the game.
final class DownloadController: UIViewController {
    /// `done` is about the app's own files, `filled` and `without` about the player's.
    enum Choice { case done, folder, filled, without, older(URL) }

    /// Whether the download was running, so that it goes on after the app was ended.
    private static let runningKey = "downloading"

    private let download: Download
    private let choice: (Choice) -> Void
    private let update: Bool
    /// The update can wait: the older files do as well.
    private var patch: Bool
    /// When the player last asked for another try, which shows for a moment.
    private var tried: CFTimeInterval?
    /// When the second button last paused. Then it soon says something else, which a quick second press does not mean.
    private var paused: CFTimeInterval?
    private let repair: Bool
    /// What the player's own folder lacks. Then only that is downloaded, into it.
    private let lacks: String?
    /// The player's own folder is of another release. It is left alone, and the app's own files are offered.
    private let foreign: Bool
    /// Those are here already.
    private let ready: Bool
    private var note: String?
    /// The files are all there, and yet the game does not open.
    private var broken: Bool
    /// The player's answer about mobile data. It outlives the app being ended, but counts only for the same files, the
    /// same version of the app, and until the player pauses.
    private var mobileData = false {
        didSet { UserDefaults.standard.set(mobileData ? agreed : nil, forKey: Self.mobileDataKey) }
    }
    /// What the answer is for.
    private let agreed: String
    private static let mobileDataKey = "downloadOverMobileData"
    private static let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "?"
    private var network: NWPath?
    private let monitor = NWPathMonitor()
    private var timer: Timer?
    private var background = UIBackgroundTaskIdentifier.invalid
    private var speed = Speed()

    /// The stage that the download was in when this looked last. It is told only when a later one is reached.
    private var stage: Int?
    /// Something was downloaded here, so its end is worth a word.
    private var fetched = false
    /// Everything is here, and the player has not gone in yet.
    private var finished = false

    private let back = UIColor(red: 0.05, green: 0.09, blue: 0.16, alpha: 1)
    private lazy var pictures = Show(back: back)
    private let heading = UILabel()
    private let detail = UILabel()
    /// Both.
    private lazy var said = Look.scrolling([heading, detail])
    private let bar = ProgressBar()
    private let reached = UILabel()
    private let amount = UILabel()
    /// `detail`, small, while the pictures play.
    private let hint = UILabel()
    private let column = UIStackView()
    private let foot = UIStackView()
    /// Below the pictures, or in the middle as a question.
    private var low: [NSLayoutConstraint] = []
    private var middle: [NSLayoutConstraint] = []
    /// The first button in the colours of the game, but not while it would only stop what goes on.
    private var goes: Bool? {
        didSet {
            guard let goes, goes != oldValue else { return }
            Look.style(main, main: goes)
        }
    }
    private let main = UIButton(configuration: .filled())
    private let second = UIButton(configuration: .gray())
    /// Behind a question.
    private var panel: UIView?

    /// With `repair` it checks all files at once and brings the damaged ones again. `own` is a folder of the
    /// player's that lacks something.
    init(_ download: Download, note: String?, repair: Bool = false, own: URL? = nil, choice: @escaping (Choice) -> Void) {
        self.download = download
        self.repair = repair
        self.note = note
        self.choice = choice
        foreign = own.map(download.foreign) ?? false
        ready = foreign && download.current != nil
        lacks = foreign ? nil : own.flatMap(download.lacks)
        broken = lacks == nil && !foreign && download.current != nil
        update = lacks == nil && !foreign && download.outdated
        patch = update && download.olderPlays
        agreed = Self.build + "|" + (lacks == nil ? "" : own?.path ?? "")
        // A check of files that were complete is another download.
        if repair { UserDefaults.standard.removeObject(forKey: Self.mobileDataKey) }
        mobileData = UserDefaults.standard.string(forKey: Self.mobileDataKey) == agreed
        fr_fetch_bring(download.fetch, lacks == nil ? nil : own?.path)
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .fullScreen
    }

    required init?(coder: NSCoder) { fatalError("made in code only") }

    override var supportedInterfaceOrientations: UIInterfaceOrientationMask { .landscape }
    override var prefersStatusBarHidden: Bool { true }

    override func viewDidLoad() {
        super.viewDidLoad()
        overrideUserInterfaceStyle = .dark
        Look.read(download.folder(older: true))
        view.backgroundColor = back
        pictures.frame = view.bounds
        pictures.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(pictures)
        heading.font = Look.font(.title1, 26)
        heading.textColor = Look.gold
        detail.font = Look.text(.body)
        detail.textColor = Look.words
        amount.font = UIFontMetrics(forTextStyle: .callout).scaledFont(for: .monospacedDigitSystemFont(ofSize: 16, weight: .regular))
        reached.font = Look.font(.headline, 17)
        hint.font = Look.text(.footnote)
        hint.textColor = UIColor(white: 1, alpha: 0.85)
        for label in [heading, detail, reached, amount, hint] {
            label.numberOfLines = 0
            label.adjustsFontForContentSizeCategory = true
        }
        main.addAction(UIAction { [weak self] _ in self?.press() }, for: .touchUpInside)
        second.addAction(UIAction { [weak self] _ in self?.pressSecond() }, for: .touchUpInside)
        let buttons = UIStackView(arrangedSubviews: [second, main])
        buttons.spacing = 12
        buttons.distribution = .fillEqually
        pictures.dots.setContentHuggingPriority(.required, for: .horizontal)
        pictures.dots.setContentCompressionResistancePriority(.required, for: .horizontal)
        let line = UIStackView(arrangedSubviews: [reached, pictures.dots])
        line.alignment = .center
        let counts = UIStackView(arrangedSubviews: [amount, hint])
        counts.axis = .vertical
        counts.spacing = 2
        foot.addArrangedSubview(counts)
        foot.addArrangedSubview(buttons)
        for part in [pictures.words, said, line, bar, foot] { column.addArrangedSubview(part) }
        column.axis = .vertical
        column.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(column)
        panel = Look.panel(behind: column, in: view)
        Look.style(second, main: false)
        let safe = view.safeAreaLayoutGuide
        middle = [
            column.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            column.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            column.wide(540),
            column.widthAnchor.constraint(lessThanOrEqualTo: safe.widthAnchor, constant: -52),
            column.heightAnchor.constraint(lessThanOrEqualTo: safe.heightAnchor, constant: -36),
        ]
        low = [
            column.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 20),
            column.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: -20),
            column.bottomAnchor.constraint(equalTo: safe.bottomAnchor, constant: -12),
        ]
        for (side, by) in [(UISwipeGestureRecognizer.Direction.left, 1), (.right, -1)] {
            let swipe = Swipe(target: self, action: #selector(turn))
            (swipe.direction, swipe.by) = (side, by)
            view.addGestureRecognizer(swipe)
        }
        view.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
        monitor.pathUpdateHandler = { [weak self] path in self?.network = path }
        monitor.start(queue: .main)
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(hidden), name: UIApplication.didEnterBackgroundNotification, object: nil)
        center.addObserver(self, selector: #selector(shown), name: UIApplication.willEnterForegroundNotification, object: nil)
        // An update that only moves files over has nothing to ask.
        let free = update && download.status.total == 0
        if repair || !broken && (free || UserDefaults.standard.bool(forKey: Self.runningKey)) { start() }
        show()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        said.flashScrollIndicators()
        timer = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in self?.show() }
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        arrange()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        pictures.play(false)
        timer?.invalidate()
        monitor.cancel()
        UIApplication.shared.isIdleTimerDisabled = false
    }

    // MARK: What the player does

    private var running: Bool {
        ![FRFetchIdle, FRFetchReady, FRFetchFailed].contains(download.status.phase)
    }

    @objc private func turn(_ swipe: Swipe) { pictures.turn(swipe.by) }
    @objc private func tapped() { pictures.turn(1) }

    private func press() {
        let status = download.status
        if finished {
            leave(lacks == nil ? .done : .filled)
        } else if ready {
            leave(.done)
        } else if status.phase == FRFetchWaiting {
            if status.problem == FRFetchNotAllowed { return ask() }
            tried = CACurrentMediaTime()
            fr_fetch_hurry(download.fetch)
            show()
        } else if running {
            UserDefaults.standard.set(false, forKey: Self.runningKey)
            mobileData = false
            fr_fetch_pause(download.fetch)
        } else if !mobileData, network?.isExpensive == true || network?.isConstrained == true {
            ask()
        } else {
            start()
        }
    }

    private func pressSecond() {
        if let paused, CACurrentMediaTime() - paused < 1 { return }
        // While it waits, the first button is for another try, and a player who needs the files can only pause here.
        // The button may still say so when it waits no longer.
        let pauses = second.configuration?.title == "Pause"
        // The files so far stay for another time.
        fr_fetch_pause(download.fetch)
        UserDefaults.standard.set(false, forKey: Self.runningKey)
        mobileData = false
        if pauses {
            paused = CACurrentMediaTime()
            show()
        } else if let lacks {
            download.playWithout(lacks)
            leave(.without)
        } else if patch {
            if let older = download.goBack() { return leave(.older(older)) }
            // They are not whole any more.
            patch = false
            show()
        } else {
            leave(.folder)
        }
    }

    private func ask() {
        let size = Self.bytes(download.status.total - min(download.status.done, download.status.total))
        let alert = UIAlertController(
            title: "Use cellular data?",
            message: "You may not be on regular Wi-Fi. There's up to \(size) left to download, and your carrier may charge you for it.",
            preferredStyle: .alert)
        alert.addAction(UIAlertAction(title: "Wait for Wi-Fi", style: .cancel) { [weak self] _ in
            self?.mobileData = false
            self?.start()
        })
        alert.addAction(UIAlertAction(title: "Use cellular data", style: .default) { [weak self] _ in
            self?.mobileData = true
            self?.start()
        })
        present(alert, animated: true)
    }

    private func start() {
        UserDefaults.standard.set(true, forKey: Self.runningKey)
        let problem = download.status.problem
        fr_fetch_start(download.fetch, mobileData, broken || problem == FRFetchDisk)
        (broken, note) = (false, nil)
        speed = Speed()
        show()
    }

    private func leave(_ choice: Choice) {
        timer?.invalidate()
        timer = nil
        // From below, so that a question on top of this screen goes too.
        presentingViewController?.dismiss(animated: true) { [choice, tell = self.choice] in tell(choice) }
    }

    /// The game goes away. What was fetched stays, and the download goes on the next time.
    func end() {
        timer?.invalidate()
        timer = nil
        monitor.cancel()
        fr_fetch_pause(download.fetch)
        UIApplication.shared.isIdleTimerDisabled = false
        endBackground()
    }

    // MARK: Leaving the screen

    /// The system gives some seconds more, which finish what is on its way. Then the download stops
    /// cleanly, before the app is frozen in the middle of it.
    @objc private func hidden() {
        pictures.rest()
        guard running else { return }
        background = UIApplication.shared.beginBackgroundTask { [weak self] in
            guard let self else { return }
            fr_fetch_pause(download.fetch)
            endBackground()
        }
    }

    @objc private func shown() {
        endBackground()
        pictures.settle()
        guard UserDefaults.standard.bool(forKey: Self.runningKey) else { return }
        if running { fr_fetch_hurry(download.fetch) } else { start() }
    }

    private func endBackground() {
        guard background != .invalid else { return }
        UIApplication.shared.endBackgroundTask(background)
        background = .invalid
    }

    // MARK: What it shows

    /// The pictures play while something goes on. A question or an error has the screen for itself.
    private func arrange() {
        let play = running || finished
        goes = finished || !running || download.status.phase == FRFetchWaiting
        let large = traitCollection.preferredContentSizeCategory.isAccessibilityCategory
        let small = large || view.bounds.width < 600
        pictures.crowded = large && view.bounds.height < 500
        let across: NSLayoutConstraint.Axis = play && !small ? .horizontal : .vertical
        if foot.axis != across || foot.spacing == 0 {
            foot.axis = across
            foot.alignment = across == .horizontal ? .center : .fill
            foot.spacing = across == .horizontal ? 20 : play ? 8 : 16
        }
        guard play == middle[0].isActive || !middle[0].isActive && !low[0].isActive else { return }
        NSLayoutConstraint.deactivate(play ? middle : low)
        NSLayoutConstraint.activate(play ? low : middle)
        column.spacing = play ? 8 : 16
        foot.spacing = across == .horizontal ? 20 : play ? 8 : 16
        for label in [heading, detail, amount] { label.textAlignment = play ? .natural : .center }
        panel?.isHidden = play
        pictures.play(play)
    }

    /// All is here: say so once, over the last picture, and go in at a press.
    private func finish() {
        finished = true
        UIApplication.shared.isIdleTimerDisabled = false
        endBackground()
        bar.part = 1
        bar.isHidden = false
        for part in [said, reached, pictures.dots, amount, hint, second] { part.isHidden = true }
        pictures.words.isHidden = false
        pictures.end("Your world is ready", "Everything's here. Come on in!")
        set(main, "Play")
        arrange()
    }

    private func show() {
        if finished { return }
        let status = download.status
        if status.phase == FRFetchReady, !broken, !ready {
            mobileData = false
            UserDefaults.standard.set(false, forKey: Self.runningKey)
            if timer != nil { if fetched { finish() } else { leave(lacks == nil ? .done : .filled) } }
            return
        }
        if !running {
            endBackground()
            // The app may have been frozen before the pause at its end took hold.
            let wanted = UserDefaults.standard.bool(forKey: Self.runningKey)
            if status.phase == FRFetchIdle, wanted, timer != nil, UIApplication.shared.applicationState == .active {
                return start()
            }
        }
        // Without a connection there is nothing to stay awake for.
        let away = [FRFetchOffline, FRFetchNotAllowed].contains(status.problem)
        UIApplication.shared.isIdleTimerDisabled = running && !away
        let (done, total) = (Self.bytes(status.done), Self.bytes(status.total))
        let counted = status.total > 0 && (running || status.done > 0)
        let device = UIDevice.current.model
        bar.isHidden = !counted
        bar.part = status.total > 0 ? Double(status.done) / Double(status.total) : 0
        amount.isHidden = !counted
        amount.text = "\(done) of \(total)"
        var button = status.done > 0 ? "Resume" : "Download"
        let own = "I have the files"
        var other = lacks != nil ? "Play without them" : patch ? "Play now, update later" : own
        let needed = update && !patch ? " You need this update to play." : ""
        switch status.phase {
        case FRFetchListing, FRFetchComparing, FRFetchChecking:
            heading.text = status.phase == FRFetchListing ? "Getting ready" : "Checking your files"
            detail.text = "This won't use much data."
            amount.text! += " checked"
            button = "Pause"
        case FRFetchDownloading:
            heading.text = "Downloading"
            detail.text = "Keep the app open. If you leave, the download picks up where it left off when you come back."
            speed.take(status.done)
            if let left = speed.left(status.total - min(status.done, status.total)) { amount.text! += "  ·  \(left)" }
            button = "Pause"
        case FRFetchWaiting:
            speed = Speed()
            let trying = tried.map { CACurrentMediaTime() - $0 < 1.5 } ?? false
            (heading.text, detail.text) = Self.waiting(status)
            detail.text! += needed
            button = status.problem == FRFetchNotAllowed ? "Use cellular data" : trying ? "Trying…" : "Try again"
            if other == own { other = "Pause" }
        case FRFetchFailed:
            (heading.text, detail.text) = Self.failed(status, device)
            button = status.problem == FRFetchDisk ? "Check and try again" : "Try again"
        default:
            let (disk, room) = (Self.bytes(status.disk), Self.bytes(status.need))
            let takes = "\(total) over Wi-Fi. They take up \(disk) on this \(device), and you'll need \(room) free to install them."
            if broken {
                heading.text = "The game won't open"
                detail.text = "Some game files may be damaged. The app can check them and replace any bad ones. Your character is safe."
                button = "Check files"
            } else if let lacks, status.done == 0 {
                heading.text = "Some files are missing"
                detail.text = "Your copy of the game isn't complete. \(lacks) You can download just what's missing: \(total). You'll need \(room) free on this \(device). Without it, parts of the game will be empty or invisible."
            } else if foreign {
                heading.text = "Different game version"
                detail.text = "Your copy of the game is a different version, or some of its files are damaged. The app won't change it. "
                if ready {
                    detail.text! += "You can play with the app's own files instead."
                    button = "Use the app's files"
                } else {
                    detail.text! += "It can download its own files instead: \(takes)"
                }
            } else if status.done > 0 {
                heading.text = "Download paused"
                detail.text = "Your progress is saved." + needed
            } else if update {
                heading.text = patch ? "Update available" : "Time to update"
                detail.text = (patch ? "New game files are ready" : "This version of the app needs new game files before you can play")
                    + ": up to \(total). You'll need \(room) free on this \(device). Your character is safe."
                    + (patch ? " You can also play now and update later." : "")
            } else {
                heading.text = "Download the game"
                detail.text = "Free Realms needs the original game files, which don't come with this app. You can download them from the community server: \(takes)"
            }
        }
        if let note, !running { detail.text = note + "\n\n" + (detail.text ?? "") }
        tell(status, download.reason)
        set(main, button)
        set(second, other)
        // Nothing for most players: only before the download, and when it has failed.
        second.isHidden = other == own && (running || status.phase == FRFetchIdle && status.done > 0 && !broken && !foreign)
        arrange()
    }

    /// What the pictures leave room for: waiting is said in full, the rest in small.
    private func tell(_ status: FRFetchStatus, _ reason: String?) {
        let waits = status.phase == FRFetchWaiting
        let plays = running && !waits
        pictures.waits = waits
        detail.textColor = waits ? .label : Look.words
        said.isHidden = plays
        pictures.words.isHidden = !plays
        pictures.dots.isHidden = !plays
        (reached.isHidden, hint.isHidden) = (!plays, !plays && reason == nil)
        guard plays else { return hint.text = reason }
        hint.text = detail.text
        guard status.phase == FRFetchDownloading else { return reached.text = heading.text }
        fetched = true
        let now = ProgressBar.stage(status.done, status.total)
        reached.text = now.map { ProgressBar.stages[$0].words } ?? "Your adventure is on its way"
        if let now, let before = stage, now > before {
            bar.shine()
            UIAccessibility.post(notification: .announcement, argument: reached.text)
            if now == ProgressBar.stages.count - 1 { pictures.reveal() }
        }
        stage = now ?? -1
    }

    private func set(_ button: UIButton, _ title: String) {
        if button.configuration?.title != title { button.configuration?.title = title }
    }

    private static func waiting(_ status: FRFetchStatus) -> (String, String) {
        switch status.problem {
        case FRFetchOffline: return ("You're offline", "The download will pick up when you're back online.")
        case FRFetchNotAllowed: return ("Waiting for Wi-Fi", "The download will pick up when you're back on Wi-Fi. You can also use cellular data.")
        default: return ("Can't reach the download server", "Retrying…" + (status.done > 0 ? " Your progress is saved." : ""))
        }
    }

    private static func failed(_ status: FRFetchStatus, _ device: String) -> (String, String) {
        switch status.problem {
        case FRFetchNoSpace:
            return ("Not enough storage", "Free up \(status.need > 0 ? "\(bytes(status.need)) more" : "some space") on this \(device), then try again.")
        case FRFetchDamaged:
            return ("Couldn't finish the download", "Some files kept arriving damaged, so they weren't saved. Try again in a few minutes.")
        case FRFetchRelease:
            return ("Can't use this download", "The app couldn't verify the list of files, so nothing was changed. Check for an app update, or try again later.")
        case FRFetchDisk:
            return ("Couldn't save the files", "This \(device) couldn't read or save a file. Restart it, then try again.")
        default:
            return ("Couldn't finish the download", (status.done > 0 ? "Your progress is saved. " : "") + "Try again in a few minutes.")
        }
    }

    /// As the device's own settings count, a gigabyte is a thousand megabytes. Never kilobytes, and only nothing is 0.
    private static func bytes(_ count: UInt64) -> String {
        let tenths = count == 0 ? 0 : max((count + 50_000) / 100_000, 1)
        if tenths >= 10_000 { return String(format: "%.2f GB", Double(count) / 1e9) }
        return tenths % 10 == 0 ? "\(tenths / 10) MB" : "\(tenths / 10).\(tenths % 10) MB"
    }
}

/// How fast it was over the last seconds, and so how long it still takes.
private struct Speed {
    private var seen: [(at: CFTimeInterval, bytes: UInt64)] = []

    mutating func take(_ bytes: UInt64) {
        let now = CACurrentMediaTime()
        seen.append((now, bytes))
        seen.removeAll { now - $0.at > 15 }
    }

    func left(_ bytes: UInt64) -> String? {
        guard let first = seen.first, let last = seen.last, last.at - first.at > 4, last.bytes > first.bytes else { return nil }
        let minutes = Double(bytes) / (Double(last.bytes - first.bytes) / (last.at - first.at)) / 60
        return minutes < 1 ? "less than a minute left" : "about \(Int(minutes.rounded(.up))) min left"
    }
}

/// A swipe that knows which picture it leads to.
private final class Swipe: UISwipeGestureRecognizer { var by = 0 }

extension UIView {
    /// This wide, or as wide as a narrow window lets it be.
    func wide(_ width: CGFloat) -> NSLayoutConstraint {
        let wide = widthAnchor.constraint(equalToConstant: width)
        wide.priority = .defaultHigh
        return wide
    }
}
