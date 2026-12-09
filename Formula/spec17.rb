class Spec17 < Formula
  desc "CLI, MCP server and web dashboard for spec-driven-development evidence"
  homepage "https://spec17.dev"
  license :cannot_represent

  # Begin stable release
  version "0.11.0"

  on_macos do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.11.0/spec17-0.11.0-darwin-aarch64.tar.gz"
      sha256 "411712f6f32bda0ead520c96081d4ce6a8713207437b6a13447bb2cd46bce71d"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.11.0/spec17-0.11.0-linux-aarch64.tar.gz"
      sha256 "42954d1242a94c16bcd00f3e96ff07adb8f9de8e9602eb86fd600897d06f0a28"
    end
    on_intel do
      url "https://github.com/kpavlov/spec17/releases/download/v0.11.0/spec17-0.11.0-linux-x86_64.tar.gz"
      sha256 "345570e6b33fbf70ee8b87ebb4f130984d7a88a89b4422d6c97fd2e62a70e01d"
    end
  end

  # End stable release

  conflicts_with "spec17-dev", because: "both install a spec17 binary"

  # (NFR-13) HEAD is available before the first tagged release.
  head do
    url "https://github.com/kpavlov/spec17.git", branch: "main"
    depends_on "node" => :build
    depends_on "pnpm" => :build
    depends_on "rust" => :build
  end

  def install
    if build.head?
      cd "web" do
        system "pnpm", "install", "--frozen-lockfile", "--store-dir", buildpath/".pnpm-store"
        system "pnpm", "run", "build"
      end
      ENV["SKIP_WEB_BUILD"] = "1"
      system "cargo", "install", *std_cargo_args(path: "server")
    else
      bin.install "spec17"
    end
  end

  test do
    system "#{bin}/spec17", "--version"
  end
end
