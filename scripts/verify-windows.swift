import Foundation
import CryptoKit

struct Release: Decodable {
    let version: String
    let sha256: String
    let signature: String
}
func reject() -> Never {
    FileHandle.standardError.write(Data("Invalid Windows update\n".utf8))
    exit(1)
}
guard CommandLine.arguments.count == 4 else { reject() }
let keyText = try String(contentsOfFile: CommandLine.arguments[1], encoding: .utf8)
guard let raw = Data(base64Encoded: keyText.trimmingCharacters(in: .whitespacesAndNewlines)) else { reject() }
let key = try Curve25519.Signing.PublicKey(rawRepresentation: raw)
let manifest = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[2]))
let item = try JSONDecoder().decode(Release.self, from: manifest)
let exe = URL(fileURLWithPath: CommandLine.arguments[3])
let data = try Data(contentsOf: exe, options: .mappedIfSafe)
let digest = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
let message = Data("ieorok-windows-x64-v1\n\(item.version)\n\(digest)\n".utf8)
guard item.sha256 == digest,
      exe.lastPathComponent == "Ieorok-\(item.version)-Windows-x64-Setup.exe",
      let signature = Data(base64Encoded: item.signature),
      key.isValidSignature(signature, for: message) else { reject() }
print("Verified Windows installer and manifest for \(item.version)")
