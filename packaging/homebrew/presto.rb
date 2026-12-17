# Homebrew formula template for presto. Not published: packaging/README.md says how.
# packaging/render.sh fills @VERSION@ and each @SHA256_<TARGET>@ from the release's own
# `presto-<target>.tar.gz.sha256` files and writes the finished formula.
class Presto < Formula
  desc "A fast Maestro-compatible end-to-end test runner for mobile apps"
  homepage "https://github.com/marksmayo/presto"
  version "@VERSION@"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/marksmayo/presto/releases/download/v@VERSION@/presto-aarch64-apple-darwin.tar.gz"
      sha256 "@SHA256_AARCH64_APPLE_DARWIN@"
    end
    on_intel do
      url "https://github.com/marksmayo/presto/releases/download/v@VERSION@/presto-x86_64-apple-darwin.tar.gz"
      sha256 "@SHA256_X86_64_APPLE_DARWIN@"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/marksmayo/presto/releases/download/v@VERSION@/presto-aarch64-unknown-linux-musl.tar.gz"
      sha256 "@SHA256_AARCH64_UNKNOWN_LINUX_MUSL@"
    end
    on_intel do
      url "https://github.com/marksmayo/presto/releases/download/v@VERSION@/presto-x86_64-unknown-linux-musl.tar.gz"
      sha256 "@SHA256_X86_64_UNKNOWN_LINUX_MUSL@"
    end
  end

  def install
    bin.install "presto"
  end

  test do
    assert_match "presto #{version}", shell_output("#{bin}/presto --version")
  end
end
