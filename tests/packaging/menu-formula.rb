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
  contents = path.read
  # Simulate the next packaging revision without publishing another source tag.
  contents = contents.sub("  desc ", "  revision 1\n  desc ") if revision
  formula = Formulary.from_contents(name, path, contents)
  abort "Expected qualified engine" unless formula.deps.any? { |dep| dep.name == "nashabanov/moth/moth-xray" }
  abort "Wrong source tag" unless formula.stable.specs[:tag] == "v#{formula.version}"

  def formula.buildpath = Pathname.pwd
  Dir.chdir(source) { formula.install }
  keg = Keg.new(formula.prefix.realpath)
  keg.optlink
  if name == "moth-menu"
    abort "Unexpected public command" if formula.bin.exist?
    app = formula.opt_libexec/"Moth.app"
    system("/usr/bin/codesign", "--verify", "--deep", "--strict", app.to_s, exception: true)
    abort "Wrong version" unless IO.popen([(app/"Contents/MacOS/moth").to_s, "--version"], &:read).strip == "moth #{formula.version}"
  end
  keg
end

cli = install_checkout(source, "moth")
cli.link
command = HOMEBREW_PREFIX/"bin/moth"
original = command.realpath
first = install_checkout(source, "moth-menu")
first_path = Pathname(first.to_s)
app = HOMEBREW_PREFIX/"opt/moth-menu/libexec/Moth.app"
abort "Wrong app" unless app.realpath == first_path/"libexec/Moth.app"
system(root.join("launch").to_s, app.to_s, exception: true)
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
