cask "jura-trace" do
  version "1.3.0"
  sha256 "986525c900a2fd1885f08af1c60f0fe21d76225d1c0cb4b1c6f0632536862433"

  url "https://github.com/Jura-Labs/jura-trace/releases/download/v#{version}/JuraTrace-#{version}-macOS-AppleSilicon.dmg",
      verified: "github.com/Jura-Labs/jura-trace/"
  name "Jura Trace"
  desc "Examine images and sign your own, with Content Credentials, on your computer"
  homepage "https://juralabs.org/download"

  livecheck do
    url :url
    strategy :github_latest
  end

  # The app updates itself (Tauri updater).
  auto_updates true
  depends_on arch: :arm64
  depends_on macos: :ventura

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
