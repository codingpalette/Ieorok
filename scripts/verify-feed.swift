// Verify with the shipped public key, independent of the signer's keychain.
import Foundation
import CryptoKit

func reject(_ reason: String) -> Never {
    FileHandle.standardError.write(Data("Invalid Sparkle release: \(reason)\n".utf8))
    exit(1)
}

guard CommandLine.arguments.count == 4 else { reject("expected public key, feed and DMG") }
let keyText = try String(contentsOfFile: CommandLine.arguments[1], encoding: .utf8)
guard let raw = Data(base64Encoded: keyText.trimmingCharacters(in: .whitespacesAndNewlines)) else { reject("key") }
let key = try Curve25519.Signing.PublicKey(rawRepresentation: raw)
let feed = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[2]))
let dmg = URL(fileURLWithPath: CommandLine.arguments[3])
let archive = try Data(contentsOf: dmg, options: .mappedIfSafe)

guard let marker = feed.range(of: Data("<!-- sparkle-signatures:\n".utf8), options: .backwards),
      let trailer = String(data: feed[marker.upperBound...], encoding: .utf8) else { reject("missing signature") }
let lines = trailer.split(separator: "\n")
guard lines.count == 3, lines[0].hasPrefix("edSignature: "), lines[1] == "length: \(marker.lowerBound)",
      lines[2] == "-->", let signature = Data(base64Encoded: String(lines[0].dropFirst("edSignature: ".count))),
      key.isValidSignature(signature, for: feed.prefix(marker.lowerBound)) else { reject("feed signature") }

let xml = try XMLDocument(data: feed, options: [.nodeLoadExternalEntitiesNever])
func value(_ xpath: String) throws -> String {
    let nodes = try xml.nodes(forXPath: xpath)
    guard nodes.count == 1, let text = nodes.first?.stringValue else { reject(xpath) }
    return text
}
let version = try value("/rss/channel/item/sparkle:version")
let enclosure = "/rss/channel/item/enclosure/@"
guard try value("/rss/channel/sparkle:bundleIdentifier") == "app.ieorok.script",
      dmg.lastPathComponent == "Ieorok-\(version)-macOS-arm64.dmg",
      try value(enclosure+"url") == "https://github.com/codingpalette/Ieorok/releases/download/v\(version)/\(dmg.lastPathComponent)",
      try value(enclosure+"length") == String(archive.count),
      let sig = try Data(base64Encoded: value(enclosure+"sparkle:edSignature")),
      key.isValidSignature(sig, for: archive) else { reject("DMG signature or release metadata") }
print("Verified appcast and DMG for \(version)")
