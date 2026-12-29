# Verify workflow boundaries without invoking GitHub Actions.
require "json"
require "yaml"

abort "Moth recipes belong in the shared tap" if File.exist?("Formula")
migrations = JSON.parse(File.read("tap_migrations.json"))
%w[moth moth-menu moth-xray].each do |name|
  abort "Missing migration for #{name}" unless migrations[name] == "nashabanov/tap"
end

def load_workflow(name)
  YAML.load_file(".github/workflows/#{name}.yml")
end

ci = load_workflow("ci")
release = load_workflow("release-macos")
rig = load_workflow("macos-rig")
manual = load_workflow("macos-utun")
events = release["on"] || release[true]
jobs = release.fetch("jobs")
all_jobs = [ci, release, rig, manual].flat_map { |w| w.fetch("jobs").values }
macs = all_jobs.select { |j| j["runs-on"].to_s.start_with?("macos-") }
abort "Expected one Mac allocation" unless macs == [rig.dig("jobs", "mac")]
abort "Unexpected automatic release build" unless events.fetch("push") == {"tags" => ["v*"]}
abort "Default token can write" unless release["permissions"] == { "contents" => "read" }
abort "Unexpected registry writers" unless all_jobs.select { |j|
  j.dig("permissions", "packages") == "write"
} == [jobs.fetch("promote")]
promote = jobs.fetch("promote")
abort "Missing approval boundary" unless promote["environment"] == "homebrew-packages" &&
  promote.fetch("if").include?("github.actor == github.repository_owner") &&
  promote.fetch("if").include?("github.ref == 'refs/heads/main'") &&
  promote.fetch("if").include?("inputs.mode == 'promote'")
%w[check dual-stack].each do |name|
  condition = jobs.fetch(name).fetch("if")
  abort "Unexpected candidate trigger" unless condition == "github.event_name == 'workflow_dispatch' && inputs.mode == 'build'"
end
abort "Candidate must run portable checks" unless jobs.dig("check", "uses") == "./.github/workflows/ci.yml"
abort "Candidate must use the shared Mac" unless jobs.dig("dual-stack", "with", "candidate") == true &&
  jobs.dig("dual-stack", "uses") == "./.github/workflows/macos-rig.yml"
abort "Draft must use Linux" unless jobs.dig("draft", "runs-on") == "ubuntu-latest" &&
  jobs.dig("draft", "if").include?("!contains(github.ref_name, '-rc.')")
draft = jobs.fetch("draft").fetch("steps").map { |s| s["run"] }.join
%w[head_sha workflow_dispatch success macos-arm64 sha256sum].each do |check|
  abort "Missing draft check: #{check}" unless draft.include?(check)
end
steps = macs.first.fetch("steps")
build = steps.map { |s| s["run"] }.join("\n")
%w[cli-release.sh menu-release.sh ci_single_route.py ci_install.sh ci_full_tunnel.py ci_packages.sh
   check-pour.sh --fail-under-lines].each do |check|
  abort "Missing native check: #{check}" unless build.include?(check)
end
%w[homebrew-arm64 macos-arm64 rust-coverage].each do |name|
  abort "Missing artifact: #{name}" unless steps.any? { |s| s.dig("with", "name") == name }
end
setup = build.index("brew install nashabanov/tap/moth-xray")
abort "Install the dependency first" unless setup && setup < build.index("brew install --build-bottle")
pour = build.split("brew uninstall nashabanov/tap/moth nashabanov/tap/moth-menu").last
abort "Restore formula trust after uninstall" unless pour.split("brew install ./bottles").first.include?(
  "brew trust --formula nashabanov/tap/moth nashabanov/tap/moth-menu"
)
abort "Missing shared tap staging" unless build.include?("brew tap nashabanov/tap") &&
  build.include?("tap-revision") && build.include?("git -C \"$tap\" diff")
abort "Legacy tap used in the builder" if build.include?("brew tap nashabanov/moth")
abort "Incomplete review artifact" unless steps.any? { |s|
  s.dig("with", "name") == "homebrew-arm64" &&
    %w[bottles/tap.patch bottles/tap-revision bottles/Formula/].all? { |entry| s.dig("with", "path").include?(entry) }
}
abort "Approval digest no longer checked" unless promote["steps"].map { |s| s["run"] }.join.include?(
  'python3 scripts/bottles.py bottles "$GITHUB_SHA" "$version" "$RUN" "$APPROVED"'
)
