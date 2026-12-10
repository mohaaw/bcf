# Homebrew Cask template for BCF — macOS.
# Replace REPLACE_ME_* from the release's SHA256SUMS.txt, verify with
# `brew audit --cask packaging/homebrew/bcf.rb`, then open a PR against
# homebrew/homebrew-cask (see PACKAGING.md). Unsigned build: first launch
# needs right-click -> Open (Gatekeeper), documented in the caveats.
cask "bcf" do
  version "REPLACE_ME_VERSION"

  sha256 "REPLACE_ME_SHA256_OF_MACOS_DMG"

  url "https://github.com/mohaaw/bcf/releases/download/v#{version}/bcf-#{version}-macos.dmg"
  name "BCF — BIOS Creator and Fixer"
  desc "Free, open-source BIOS/UEFI firmware inspector and repair toolkit"
  homepage "https://github.com/mohaaw/bcf"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: ">= :big_sur"

  app "BCF.app"

  caveats do
    <<~EOS
      BCF is an unsigned build. On first launch, right-click the app and
      choose "Open", then "Open" again, to get past Gatekeeper. After that
      it opens normally. See the README "Unsigned Builds" section.
    EOS
  end
end
