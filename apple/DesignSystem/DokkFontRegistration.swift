import CoreText
import Foundation

public enum DokkFontRegistration {
    private static let fontFileNames = [
        "JetBrainsMono-Regular",
        "JetBrainsMono-Bold",
    ]

    public static func registerBundledFonts() {
        for name in fontFileNames {
            guard let url = locateFont(named: name) else {
                print("[DokkFontRegistration] missing font \(name).ttf")
                continue
            }
            var error: Unmanaged<CFError>?
            CTFontManagerRegisterFontsForURL(url as CFURL, .process, &error)
            if let error {
                let message = CFErrorCopyDescription(error.takeUnretainedValue()) as String
                print("[DokkFontRegistration] \(name): \(message)")
            }
        }
    }

    static func locateFont(named name: String) -> URL? {
        for bundle in candidateBundles() {
            if let url = bundle.url(forResource: name, withExtension: "ttf", subdirectory: "Fonts") {
                return url
            }
            if let url = bundle.url(
                forResource: name,
                withExtension: "ttf",
                subdirectory: "Resources/Fonts"
            ) {
                return url
            }
            if let url = bundle.url(forResource: name, withExtension: "ttf") {
                return url
            }
        }
        return nil
    }

    private static func candidateBundles() -> [Bundle] {
        var bundles = [Bundle.main]
        let roots = [
            Bundle.main.resourceURL,
            Bundle.main.bundleURL,
        ].compactMap { $0 }

        for root in roots {
            guard
                let contents = try? FileManager.default.contentsOfDirectory(
                    at: root,
                    includingPropertiesForKeys: nil
                )
            else { continue }
            for url in contents where url.pathExtension == "bundle" {
                if let bundle = Bundle(url: url) {
                    bundles.append(bundle)
                }
            }
        }

        return bundles
    }
}
