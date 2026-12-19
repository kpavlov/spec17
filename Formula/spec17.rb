class Spec17 < Formula
  desc "CLI, MCP server and web dashboard for spec-driven-development evidence"
  homepage "https://spec17.dev"
  license :cannot_represent

  # Begin stable release
  version "0.13.0"

  on_macos do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.13.0/spec17-0.13.0-darwin-aarch64.tar.gz"
      sha256 "c6e17b42a4e6f90b1abfd8c61e66c3128f14808d82a633c541f129e41eefbe9b"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/kpavlov/spec17/releases/download/v0.13.0/spec17-0.13.0-linux-aarch64.tar.gz"
      sha256 "9cb12cace693c11250b5e9b3b06bbb2db03db7b18ae4fadba5bd97afe5e6ec5d"
    end
    on_intel do
      url "https://github.com/kpavlov/spec17/releases/download/v0.13.0/spec17-0.13.0-linux-x86_64.tar.gz"
      sha256 "a08deaa600063070b340df61731d798e9d2fbf7a75bc065a63721fae37674a52"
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
