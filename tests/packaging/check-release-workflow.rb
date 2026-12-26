# Verify the event and permission boundaries without invoking GitHub Actions.
require "yaml"
workflow = YAML.load_file(".github/workflows/release-macos.yml")
jobs = workflow.fetch("jobs")
events = workflow["on"] || workflow[true]
abort "Missing release branch rehearsal" unless events.dig("push", "branches") == ["release/v*"]
abort "Default token can write" unless workflow["permissions"] == { "contents" => "read" }
abort "Unexpected registry writers" unless jobs.select { |_, job|
  job.dig("permissions", "packages") == "write"
}.keys == ["promote"]
promote = jobs.fetch("promote")
abort "Missing approval boundary" unless promote["environment"] == "homebrew-packages" &&
  promote.fetch("if").include?("github.actor == github.repository_owner") &&
  promote.fetch("if").include?("github.ref == 'refs/heads/main'")
%w[archive bottles draft promote].each do |name|
  condition = jobs.fetch(name).fetch("if")
  # Evaluate only the known event comparisons as independent truth values.
  { "branch" => [true,true,false,false], "tag" => [true,true,true,false], "rc" => [true,true,false,false],
    "build" => [true,true,false,false], "promote" => [false,false,false,true],
    "pr" => [false,false,false,false] }.each do |event, expected|
    expression = condition.gsub("github.event_name == 'push'", %w[branch tag rc].include?(event).to_s)
      .gsub("github.event_name == 'workflow_dispatch'", %w[build promote].include?(event).to_s)
      .gsub("github.ref_type == 'tag'", %w[tag rc].include?(event).to_s)
      .gsub("github.actor == github.repository_owner", "true")
      .gsub("github.ref == 'refs/heads/main'", "true")
      .gsub("!contains(github.ref_name, '-rc.')", (event != "rc").to_s)
      .gsub(/inputs.mode == '(\w+)'/) { |match| ($1 == event).to_s }
    matches = expression.split("||").any? { |part| part.split("&&").all? { |v| v.strip == "true" } }
    abort "#{name} unexpected for #{event}" unless matches == expected[%w[archive bottles draft promote].index(name)]
  end
end
# --build-bottle requires every unsatisfied dependency to have a bottle.
build = jobs.fetch("bottles").fetch("steps").filter_map { |step| step["run"] }.join("\n")
setup = build.index("brew install nashabanov/moth/moth-xray")
abort "Install the upstream engine before bottling clients" unless setup && setup < build.index("brew install --build-bottle")
pour = build.split("brew uninstall nashabanov/moth/moth nashabanov/moth/moth-menu").last
abort "Restore formula trust after uninstall" unless pour.split("brew install ./bottles").first.include?(
  "brew trust --formula nashabanov/moth/moth nashabanov/moth/moth-menu"
)
