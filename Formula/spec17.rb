class Spec17 < Formula
  desc "CLI, MCP server and web dashboard for spec-driven-development evidence"
  homepage "https://spec17.dev"
  license :cannot_represent

  # Begin stable release
  version "0.14.0"

  on_macos do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.14.0/spec17-0.14.0-darwin-aarch64.tar.gz"
      sha256 "d19ad349280879fccd165e56fb1d636de89821e16c16e3984da5339dab59b3ab"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.14.0/spec17-0.14.0-linux-aarch64.tar.gz"
      sha256 "bb30a57648dceb41fbc637a0ee3fabfdf0dbfc47b95ec5e72fefa4753c3ba105"
    end
    on_intel do
      url "https://github.com/kpavlov/spec17/releases/download/v0.14.0/spec17-0.14.0-linux-x86_64.tar.gz"
      sha256 "a6b8e7c83f5988222600d9e8b568d4fa49493db6535b7255e4b73cb6f0402523"
    end
  end

  # End stable release

  conflicts_with "spec17-dev", because: "both install a spec17 binary"

  # (CI-13) HEAD is available before the first tagged release.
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
