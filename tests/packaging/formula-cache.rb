require "formulary"
require "open3"

root = Pathname(ARGV.fetch(0)).realpath
candidate = ARGV.fetch(1)
tap = Pathname(ARGV.fetch(2)).realpath
abort "Expected isolated Homebrew" unless HOMEBREW_PREFIX.realpath == (root/"brew") &&
                                        HOMEBREW_CACHE.realpath == (root/"cache")
source = "file://#{root}/source"
%w[moth moth-menu].each do |name|
  path = (tap/"Formula/#{name}.rb").realpath
  contents = path.read.sub('"https://github.com/nashabanov/moth.git",', %Q("#{source}", using: :git,))
  formula = Formulary.from_contents(name, path, contents)
  abort "Unexpected source" unless formula.stable.url.to_s == source
  cache = formula.cached_download
  abort "Expected a new private cache" unless cache.dirname.realpath == HOMEBREW_CACHE.realpath && !cache.exist?
  %w[cold stale].each do |state|
    if state == "stale"
      cache.rename(root/"#{name}-cold")
      system("git", "clone", "-q", "--depth=1", "--branch=rehearsal", source, cache.to_s, exception: true)
      system("git", "-C", cache.to_s, "tag", "v0.1.0", "HEAD", exception: true)
      abort "Candidate already cached" if system("git", "-C", cache.to_s, "cat-file", "-e", candidate, err: File::NULL)
    end
    formula.stable.fetch
    sha, result = Open3.capture2("git", "-C", cache.to_s, "rev-parse", "HEAD")
    abort "#{name} #{state} resolved #{sha.strip}, expected #{candidate}" unless result.success? && sha.strip == candidate
    puts "#{name} #{state} verified #{candidate}"
  end
end
