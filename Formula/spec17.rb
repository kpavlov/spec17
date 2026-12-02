class Spec17 < Formula
  desc "CLI, MCP server and web dashboard for spec-driven-development evidence"
  homepage "https://spec17.dev"
  license :cannot_represent

  # Begin stable release
  version "0.8.0"

  on_macos do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.8.0/spec17-0.8.0-darwin-aarch64.tar.gz"
      sha256 "db2b83581620017f936cb28aa229e0152c12297d28941be2a89c7f5e47737f42"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.8.0/spec17-0.8.0-linux-aarch64.tar.gz"
      sha256 "cd72266d829f3c55d8877fcb6fa58b77c66817ef83e5a0dd7536ce2d20c75696"
    end
    on_intel do
      url "https://github.com/kpavlov/spec17/releases/download/v0.8.0/spec17-0.8.0-linux-x86_64.tar.gz"
      sha256 "3c0e845b325331e2f0327b5aff8abadc609dc7efe36f4e959a21d8b45bef47ec"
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
