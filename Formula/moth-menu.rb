class MothMenu < Formula
  desc "Menu bar client for shared Moth proxy sessions on macOS"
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
    system "scripts/build-macos-menu.sh", "--app-only"
    libexec.install "target/Moth.app"
  end

  def caveats
    <<~EOS
      Launch the menu bar companion with:
        open "#{opt_libexec}/Moth.app"
      Quit the companion before upgrading or removing this formula.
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
