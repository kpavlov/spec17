class Spec17Dev < Formula
  desc "Prebuilt development version of spec17 for Apple Silicon"
  homepage "https://spec17.dev"
  license :cannot_represent
  url "https://github.com/kpavlov/spec17/releases/download/edge/spec17-dev.20261203211954-darwin-aarch64.tar.gz"
  version "20261203211954"
  sha256 "4e131efab190d72fe55e0efdb1e0d6401c6a8392aa0636df9840203a0fc01b74"

  depends_on :macos
  depends_on arch: :arm64
  conflicts_with "spec17", because: "both install a spec17 binary"

  def install
    bin.install "spec17"
  end

  test do
    system "#{bin}/spec17", "--version"
  end
end
