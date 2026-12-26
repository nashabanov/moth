class Moth < Formula
  desc "Xray client for macOS with a terminal dashboard and system tunnel"
  homepage "https://github.com/nashabanov/moth"
  url "https://github.com/nashabanov/moth.git", revision: "e9240673bcda36795672f0e02e859e12e4a4bd4d"
  version "0.1.0"
  license "MIT"
  head "https://github.com/nashabanov/moth.git", branch: "main"

  depends_on "rust" => :build
  depends_on arch: :arm64
  depends_on :macos
  depends_on "nashabanov/moth/moth-xray"

  def install
    ENV["MOTH_PACKAGE_XRAY"] = (HOMEBREW_PREFIX/"opt/moth-xray/bin/xray").to_s
    ENV["CARGO_TARGET_DIR"] = buildpath/"target"
    system "scripts/build-macos-tunnel.sh"
    bin.install "target/release/moth", "target/release/moth-tunnel-helper"
  end

  def caveats
    <<~EOS
      Run moth edit to save a profile. Xray on PATH takes priority over moth-xray.
      #{"For 0.1.0, add #{HOMEBREW_PREFIX}/opt/moth-xray/bin to PATH first." if version.to_s == "0.1.0"}
      Stop the daemon with the old client before upgrading.
      For system tunnels, run moth tunnel setup after installation or upgrade.
      If enrolled, run moth tunnel uninstall before removing the CLI.
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/moth --version") unless build.head?
    assert_path_exists bin/"moth-tunnel-helper"
    assert_match "setup", shell_output("#{bin}/moth tunnel --help")
  end
end
