class Spec17Dev < Formula
  desc "Prebuilt development version of spec17 for Apple Silicon"
  homepage "https://spec17.dev"
  license :cannot_represent
  url "https://github.com/kpavlov/spec17/releases/download/edge/spec17-dev.20261202214049-darwin-aarch64.tar.gz"
  version "20261202214049"
  sha256 "3c47b0d056323bfc54a3845bed6f89e8a6beeeaf5bcecea53c5f7e43c221dafd"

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
