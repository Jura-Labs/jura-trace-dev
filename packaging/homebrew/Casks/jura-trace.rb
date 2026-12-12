cask "jura-trace" do
  version "1.2.0"
  sha256 "cf81fbf3cd62f8b5be48d238b414d19c4be2bb8e6223c024754597bdd53a6b0e"

  url "https://github.com/Jura-Labs/jura-trace/releases/download/v#{version}/JuraTrace-#{version}-macOS-AppleSilicon.dmg",
      verified: "github.com/Jura-Labs/jura-trace/"
  name "Jura Trace"
  desc "Check images for signs of AI generation and editing, on your own computer"
  homepage "https://juralabs.org/download"

  livecheck do
    url :url
    strategy :github_latest
  end

  # The app updates itself (Tauri updater).
  auto_updates true
  depends_on arch: :arm64
  depends_on macos: ">= :ventura"

  app "Jura Trace.app"

  # Application Support is left out on purpose: it holds the user's signing
  # keys, watermark register and check history, which must survive a zap.
  zap trash: [
    "~/Library/Caches/org.juralabs.trace",
    "~/Library/Preferences/org.juralabs.trace.plist",
    "~/Library/Saved Application State/org.juralabs.trace.savedState",
    "~/Library/WebKit/org.juralabs.trace",
  ]
end
