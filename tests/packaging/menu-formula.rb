require "digest"
require "tmpdir"
# Exercise the formula and Homebrew's keg operations against an offline checkout.
require "formulary"
require "keg"

root = Pathname(ARGV.fetch(0)).realpath
abort "Expected isolated Homebrew" unless HOMEBREW_PREFIX.realpath == (root/"brew") &&
                                        HOMEBREW_CELLAR.realpath == (root/"brew/Cellar")
ENV["PATH"] = ARGV.fetch(1)
ENV["CARGO_NET_OFFLINE"] = "true"
source = root/"source"

def install_checkout(source, name, revision: false)
  path = source/"Formula/#{name}.rb"
  # Stage the workspace version without advertising it in the public tap.
  version = (source/"Cargo.toml").read.match(/^version = "([^"]+)"/)[1]
  contents = path.read.sub(/^  version ".*"$/, %(  version "#{version}"))
  # Simulate the next packaging revision without publishing another source tag.
  contents = contents.sub("  desc ", "  revision 1\n  desc ") if revision
  formula = Formulary.from_contents(name, path, contents)
  abort "Expected qualified engine" unless formula.deps.any? { |dep| dep.name == "nashabanov/moth/moth-xray" }
  abort "Expected pinned source" unless formula.stable.specs[:revision].to_s.match?(/\A[0-9a-f]{40}\z/)

  def formula.buildpath = Pathname.pwd
  Dir.chdir(source) { formula.install }
  keg = Keg.new(formula.prefix.realpath)
  keg.optlink
  if name == "moth-menu"
    abort "Unexpected public command" if formula.bin.exist?
    app = formula.opt_libexec/"Moth.app"
    system("/usr/bin/codesign", "--verify", "--deep", "--strict", app.to_s, exception: true)
    directory = IO.popen(["plutil", "-extract", "MothXrayDirectory", "raw", (app/"Contents/Info.plist").to_s], &:read).strip
    abort "Wrong engine directory" unless directory == (HOMEBREW_PREFIX/"opt/moth-xray/bin").to_s
    abort "Wrong version" unless IO.popen([(app/"Contents/MacOS/moth").to_s, "--version"], &:read).strip == "moth #{formula.version}"
  end
  keg
end

# Optional real upstream engine, installed only in the disposable prefix.
def install_engine(source, archive)
  path = source/"Formula/moth-xray.rb"
  engine = Formulary.from_contents("moth-xray", path, path.read)
  abort "Wrong Xray archive" unless Digest::SHA256.file(archive).hexdigest == engine.stable.checksum.hexdigest
  Dir.mktmpdir do |stage|
    Dir.chdir(stage) do
      system("unzip", "-q", archive, "xray", exception: true)
      File.chmod(0755, "xray")
      engine.install
    end
  end
  keg = Keg.new(engine.prefix.realpath)
  keg.optlink
  abort "Engine should be keg-only" unless engine.keg_only? && !(HOMEBREW_PREFIX/"bin/xray").exist?
  abort "Unexpected Xray version" unless IO.popen([(engine.opt_bin/"xray").to_s, "version"], &:read).start_with?("Xray #{engine.version} ")
  puts "Pinned Xray verified"
  # Only the peer harness uses this path. The tested daemon gets a clean PATH.
  ENV["PATH"] = "#{engine.opt_bin}:#{ENV.fetch("PATH")}"
  keg
end

archive = ARGV.fetch(2)
archive = nil if archive.empty?
engine = install_engine(source, File.expand_path(archive)) if archive
command = HOMEBREW_PREFIX/"bin/moth"
abort "Expected menu-only prefix" if command.exist? || command.symlink?
first = install_checkout(source, "moth-menu")
first_path = Pathname(first.to_s)
app = HOMEBREW_PREFIX/"opt/moth-menu/libexec/Moth.app"
abort "Wrong app" unless app.realpath == first_path/"libexec/Moth.app"
system(root.join("launch").to_s, app.to_s, exception: true)
cli = install_checkout(source, "moth")
cli.link
original = command.realpath
second = install_checkout(source, "moth-menu", revision: true)
second_path = Pathname(second.to_s)
abort "Upgrade failed" unless first_path != second_path && app.realpath == second_path/"libexec/Moth.app"
system(root.join("launch").to_s, app.to_s, exception: true)
first.optlink
abort "Rollback failed" unless app.realpath == first_path/"libexec/Moth.app"
second.uninstall(raise_failures: true)
first.uninstall(raise_failures: true)
abort "Uninstall failed" if app.exist?
abort "CLI changed" unless command.realpath == original
system(command.to_s, "--version", exception: true)

if engine
  def qualify(binary)
    system({"MOTH_TEST_KEG_ONLY" => "1"}, "python3", "-B", "tests/fixtures/release_recovery.py", binary.to_s, exception: true)
  end

  qualify(command)
  restored = install_checkout(source, "moth-menu")
  cli.unlink
  cli.uninstall(raise_failures: true)
  abort "CLI survived removal" if command.exist? || command.symlink?
  system(root.join("launch").to_s, app.to_s, exception: true)
  qualify(app/"Contents/MacOS/moth")
  restored.uninstall(raise_failures: true)
  engine.uninstall(raise_failures: true)
  replacement = install_engine(source, File.expand_path(archive))
  again = install_checkout(source, "moth")
  again.link
  qualify(command)
  again.unlink
  again.uninstall(raise_failures: true)
  replacement.uninstall(raise_failures: true)
  [command, app, HOMEBREW_PREFIX/"opt/moth-xray/bin/xray"].each do |entry|
    abort "A package survived removal" if entry.exist? || entry.symlink?
  end
end
