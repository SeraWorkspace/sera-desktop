cask "sera-desktop" do
  version "@VERSION@"
  sha256 "@SHA256@"

  url "https://github.com/SeraWorkspace/sera-desktop/releases/download/v#{version}/@DMG@"
  name "Sera Desktop"
  desc "Open data, build SeraPlot charts, export them"
  homepage "https://github.com/SeraWorkspace/sera-desktop"

  depends_on macos: ">= :catalina"

  app "Sera Desktop.app"

  zap trash: [
    "~/Library/Application Support/io.github.seraworkspace.desktop",
    "~/Library/Caches/io.github.seraworkspace.desktop",
    "~/Library/WebKit/io.github.seraworkspace.desktop",
  ]
end
