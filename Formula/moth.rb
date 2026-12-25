class Moth < Formula
  desc "Terminal client for local proxies and system tunnels on macOS"
  homepage "https://github.com/nashabanov/moth"
  url "https://github.com/nashabanov/moth.git", revision: "c600039534bc46a8e089f990aa31c9ceda083f47"
  version "0.1.0"
  license "MIT"
  head "https://github.com/nashabanov/moth.git", branch: "main"

  depends_on "rust" => :build
  depends_on arch: :arm64
  depends_on :macos
  depends_on "nashabanov/moth/moth-xray"

  def install
    ENV["CARGO_TARGET_DIR"] = buildpath/"target"
    system "scripts/build-macos-tunnel.sh"
    bin.install "target/release/moth", "target/release/moth-tunnel-helper"
  end

  def caveats
    <<~EOS
      Put the qualified Xray on PATH before starting Moth:
        export PATH="#{Formula["nashabanov/moth/moth-xray"].opt_bin}:$PATH"
      Run moth tunnel setup as the connecting user after install or upgrade.
      Run moth tunnel uninstall before removing this formula.
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/moth --version") unless build.head?
    assert_match "setup", shell_output("#{bin}/moth tunnel --help")
  end
end
