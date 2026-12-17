class Spec17 < Formula
  desc "CLI, MCP server and web dashboard for spec-driven-development evidence"
  homepage "https://spec17.dev"
  license :cannot_represent

  # Begin stable release
  version "0.12.0"

  on_macos do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.12.0/spec17-0.12.0-darwin-aarch64.tar.gz"
      sha256 "4fa5943ffe4407dcdb8fc28043e918a6f41265396eaa82c5c1e7fb219720f18a"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.12.0/spec17-0.12.0-linux-aarch64.tar.gz"
      sha256 "269826d2b90cf36a47f931927642320ca135ed2ed60ce4814aeb0d195bafebb0"
    end
    on_intel do
      url "https://github.com/kpavlov/spec17/releases/download/v0.12.0/spec17-0.12.0-linux-x86_64.tar.gz"
      sha256 "3341ebbc9f17a1d9cd02a1060466aa696a154cbfaf018c44194ae5a4f6429095"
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
