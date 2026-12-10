class MothXray < Formula
  desc "External Xray engine qualified for Moth on Apple silicon"
  homepage "https://github.com/XTLS/Xray-core"
  url "https://github.com/XTLS/Xray-core/releases/download/v26.11.9/Xray-macos-arm64-v8a.zip"
  version "26.11.9"
  sha256 "233f0c66681cd0726f81a6b2b6ed6a5710869e312047b522e46ed53035bebd26"

  keg_only "Moth requires this specific engine version"
  depends_on arch: :arm64
  depends_on :macos

  def install
    bin.install "xray"
  end

  test do
    assert_match "Xray 26.11.9", shell_output("#{bin}/xray version")
  end
end
