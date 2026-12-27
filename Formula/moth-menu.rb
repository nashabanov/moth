class MothMenu < Formula
  desc "Menu bar companion for Moth on macOS"
  homepage "https://github.com/nashabanov/moth"
  url "https://github.com/nashabanov/moth.git", revision: "4b266c6549dd1dda45b3db5651c7eaf7f57ebb66"
  version "0.1.1"
  license "MIT"
  head "https://github.com/nashabanov/moth.git", branch: "main"

  bottle do
    root_url "https://ghcr.io/v2/nashabanov/moth"
    sha256 arm64_tahoe: "1c523aa272ee9cf070fba59638bd86b8972137a03454eed71096fef3dd68c37a"
  end

  depends_on "rust" => :build
  depends_on arch: :arm64
  depends_on :macos
  depends_on "nashabanov/moth/moth-xray"

  def install
    ENV["MOTH_PACKAGE_XRAY"] = (HOMEBREW_PREFIX/"opt/moth-xray/bin/xray").to_s
    ENV["CARGO_TARGET_DIR"] = buildpath/"target"
    system "scripts/build-macos-menu.sh", "--app-only"
    libexec.install "target/Moth.app"
  end

  def caveats
    <<~EOS
      Launch the menu bar companion with:
        open "#{opt_libexec}/Moth.app"
      Quit the companion and stop the daemon before upgrading or removing it.
      The separate moth formula provides the command-line tools.
    EOS
  end

  test do
    app = libexec/"Moth.app"
    system "/usr/bin/codesign", "--verify", "--deep", "--strict", app
    assert_path_exists app/"Contents/MacOS/MothMenu"
    assert_match version.to_s, shell_output("#{app}/Contents/MacOS/moth --version") unless build.head?
    refute_path_exists bin/"moth"
  end
end
