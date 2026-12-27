import UIKit

/// The look of the game's own screens for the ones that are shown before it: the game's pictures are not
/// there yet, so all of this is drawn here.
enum Look {
    static let gold = UIColor(red: 1, green: 0.85, blue: 0.35, alpha: 1)
    /// What a page says below its title.
    static let words = UIColor(red: 0.88, green: 0.94, blue: 1, alpha: 0.95)
    static let night = [UIColor(red: 0.15, green: 0.24, blue: 0.39, alpha: 1), UIColor(red: 0.05, green: 0.09, blue: 0.16, alpha: 1)]
    static let panel = [UIColor(red: 0.29, green: 0.38, blue: 0.60, alpha: 1), UIColor(red: 0.21, green: 0.29, blue: 0.46, alpha: 1)]
    static let rim = UIColor(red: 0.52, green: 0.67, blue: 0.86, alpha: 1)
    static let row = UIColor(red: 0.09, green: 0.19, blue: 0.35, alpha: 1)

    /// The game's own letters, once its files are on the device.
    private static var letters: UIFontDescriptor?

    /// Look for them in a folder with the game's files, if there is one.
    static func read(_ game: URL?) {
        guard letters == nil, let file = game?.appendingPathComponent("client/UI/Resource/Fonts/FreeRealms.ttf"),
            // All of it: the files may be replaced while its letters are still on the screen.
            let data = try? Data(contentsOf: file) else { return }
        letters = CTFontManagerCreateFontDescriptorFromData(data as CFData).map { $0 as UIFontDescriptor }
    }

    /// For what is read rather than looked at, as large as the player wants it.
    static func text(_ style: UIFont.TextStyle) -> UIFont {
        guard let letters else { return .preferredFont(forTextStyle: style) }
        let usual = UIFont.preferredFont(forTextStyle: style, compatibleWith: .init(preferredContentSizeCategory: .large))
        return UIFontMetrics(forTextStyle: style).scaledFont(for: UIFont(descriptor: letters, size: usual.pointSize))
    }

    /// Thick letters, as large as the player wants them and a small phone has room for.
    static func font(_ style: UIFont.TextStyle, _ size: CGFloat) -> UIFont {
        if let letters {
            return UIFontMetrics(forTextStyle: style).scaledFont(for: UIFont(descriptor: letters, size: size), maximumPointSize: size * 1.6)
        }
        let plain = UIFont.systemFont(ofSize: size, weight: .heavy)
        let round = plain.fontDescriptor.withDesign(.rounded).map { UIFont(descriptor: $0, size: size) } ?? plain
        return UIFontMetrics(forTextStyle: style).scaledFont(for: round, maximumPointSize: size * 1.6)
    }

    /// Green goes on with what the player came for; the others are light brown.
    static func style(_ button: UIButton, main: Bool) {
        var look = UIButton.Configuration.plain()
        look.title = button.configuration?.title
        look.contentInsets = .init(top: 11, leading: 10, bottom: 13, trailing: 10)
        look.background.customView = Plate(main ? .main : .quiet)
        look.background.backgroundColor = .clear
        // As square as the game's own; it would be rounder with larger letters.
        look.cornerStyle = .fixed
        look.background.cornerRadius = 10
        let ink = main ? UIColor.white : UIColor(red: 0.24, green: 0.15, blue: 0.07, alpha: 1)
        look.baseForegroundColor = ink
        look.titleTextAttributesTransformer = .init { attributes in
            let middle = NSMutableParagraphStyle()
            middle.alignment = .center
            var all = attributes.merging(.init([.paragraphStyle: middle]))
            (all.font, all.foregroundColor) = (font(.headline, 17), ink)
            if main {
                let shadow = NSShadow()
                (shadow.shadowColor, shadow.shadowOffset, shadow.shadowBlurRadius) = (UIColor(white: 0, alpha: 0.55), CGSize(width: 0, height: 1), 1.5)
                all.shadow = shadow
            }
            return all
        }
        button.configuration = look
        button.configurationUpdateHandler = { button in
            button.alpha = button.isEnabled ? button.isHighlighted ? 0.8 : 1 : 0.6
        }
    }

    /// A page's ground: the colour of the night, as behind the card table.
    static func ground(_ view: UIView) {
        let night = Plate(.night)
        night.frame = view.bounds
        night.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.insertSubview(night, at: 0)
    }

    /// Words that scroll where they do not fit, with a large text on a small phone, so that the buttons
    /// under them stay on the screen.
    static func scrolling(_ words: [UIView]) -> UIScrollView {
        let (scroll, stack) = (UIScrollView(), UIStackView(arrangedSubviews: words))
        stack.axis = .vertical
        stack.spacing = 16
        stack.translatesAutoresizingMaskIntoConstraints = false
        scroll.alwaysBounceVertical = false
        // Larger than this a small phone would show a word or two at a time.
        scroll.maximumContentSizeCategory = .accessibilityLarge
        scroll.addSubview(stack)
        // It gives way before a button does.
        let height = scroll.heightAnchor.constraint(equalTo: stack.heightAnchor)
        height.priority = UILayoutPriority(740)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            stack.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            stack.widthAnchor.constraint(equalTo: scroll.widthAnchor),
            height,
        ])
        return scroll
    }

    /// A panel behind something, a little larger than that.
    static func panel(behind part: UIView, in view: UIView) -> UIView {
        let panel = Plate(.panel)
        panel.translatesAutoresizingMaskIntoConstraints = false
        view.insertSubview(panel, belowSubview: part)
        NSLayoutConstraint.activate([
            panel.topAnchor.constraint(equalTo: part.topAnchor, constant: -14),
            panel.bottomAnchor.constraint(equalTo: part.bottomAnchor, constant: 16),
            panel.leadingAnchor.constraint(equalTo: part.leadingAnchor, constant: -18),
            panel.trailingAnchor.constraint(equalTo: part.trailingAnchor, constant: 18),
        ])
        return panel
    }
}

/// A box with a gradient, a rim and, for a button, a shine on its upper half.
final class Plate: UIView {
    enum Kind { case main, quiet, panel, night }

    private let kind: Kind
    private let shine = CAGradientLayer()

    override class var layerClass: AnyClass { CAGradientLayer.self }

    init(_ kind: Kind) {
        self.kind = kind
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        let (colors, rim): ([UIColor], UIColor?)
        switch kind {
        case .main: (colors, rim) = ([UIColor(red: 0.50, green: 0.74, blue: 0.08, alpha: 1), UIColor(red: 0.27, green: 0.50, blue: 0.02, alpha: 1)], UIColor(red: 0.12, green: 0.24, blue: 0.10, alpha: 1))
        case .quiet: (colors, rim) = ([UIColor(red: 0.93, green: 0.83, blue: 0.66, alpha: 1), UIColor(red: 0.72, green: 0.57, blue: 0.38, alpha: 1)], UIColor(red: 0.30, green: 0.20, blue: 0.12, alpha: 1))
        case .panel: (colors, rim) = (Look.panel, Look.rim)
        case .night: (colors, rim) = (Look.night, nil)
        }
        let ground = layer as? CAGradientLayer
        ground?.colors = colors.map(\.cgColor)
        layer.cornerCurve = .continuous
        if let rim {
            layer.borderColor = rim.cgColor
            layer.borderWidth = kind == .panel ? 2 : 1.5
            layer.cornerRadius = kind == .panel ? 14 : 10
        }
        if kind == .main || kind == .quiet {
            shine.colors = [UIColor(white: 1, alpha: 0.45).cgColor, UIColor(white: 1, alpha: 0.08).cgColor]
            shine.cornerRadius = 7
            layer.addSublayer(shine)
        }
    }

    required init?(coder: NSCoder) { fatalError("made in code only") }

    override func layoutSubviews() {
        super.layoutSubviews()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        shine.frame = CGRect(x: 3, y: 3, width: max(bounds.width - 6, 0), height: max(bounds.height * 0.42 - 3, 0))
        CATransaction.commit()
    }
}
