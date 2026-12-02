class Spec17 < Formula
  desc "CLI, MCP server and web dashboard for spec-driven-development evidence"
  homepage "https://spec17.dev"
  license :cannot_represent

  # Begin stable release
  version "0.7.0"

  on_macos do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.7.0/spec17-0.7.0-darwin-aarch64.tar.gz"
      sha256 "dad1523845d04aafb4fe40f585a44433f9c9af11c19eb1160cfba99923819568"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.7.0/spec17-0.7.0-linux-aarch64.tar.gz"
      sha256 "326556dda0787b76b235ddd2c54950b40d11f67fdc7ffa70d21d60285a3b4c8b"
    end
    on_intel do
      url "https://github.com/kpavlov/spec17/releases/download/v0.7.0/spec17-0.7.0-linux-x86_64.tar.gz"
      sha256 "9d65fc90b843628790a72e30404435e69caabf443a42365ed03fa4f99290a55b"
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
