class Spec17 < Formula
  desc "CLI, MCP server and web dashboard for spec-driven-development evidence"
  homepage "https://spec17.dev"
  license :cannot_represent

  # Begin stable release
  version "0.10.0"

  on_macos do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.10.0/spec17-0.10.0-darwin-aarch64.tar.gz"
      sha256 "514428d15f2a9fc763eec7ca8f89de805a228986aeb4c58eea8ba0894f6050df"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.10.0/spec17-0.10.0-linux-aarch64.tar.gz"
      sha256 "7cac2efaf9676dd546ea02410fb1902963c8a1668831feaf889a27f194e20f9d"
    end
    on_intel do
      url "https://github.com/kpavlov/spec17/releases/download/v0.10.0/spec17-0.10.0-linux-x86_64.tar.gz"
      sha256 "6dd6ac65e32bd413881e8b04ef726a09921f9d7df6ed46961064b92ed6aa8ead"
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
