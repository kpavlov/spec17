class Spec17 < Formula
  desc "CLI, MCP server and web dashboard for spec-driven-development evidence"
  homepage "https://spec17.dev"
  license :cannot_represent

  # Begin stable release
  version "0.9.0"

  on_macos do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.9.0/spec17-0.9.0-darwin-aarch64.tar.gz"
      sha256 "512e891ddd65fc38217eabf2815338632d407172d97d5dd504840c91bc0845ad"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.9.0/spec17-0.9.0-linux-aarch64.tar.gz"
      sha256 "97f70ba5202baf67477084a0239da5acaa1abf37e57880c9d102e8686389369c"
    end
    on_intel do
      url "https://github.com/kpavlov/spec17/releases/download/v0.9.0/spec17-0.9.0-linux-x86_64.tar.gz"
      sha256 "a1af519cb529c29bbdf951f0c1ba1e3f4a2adea443ff05b50c424ba1394903cc"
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
