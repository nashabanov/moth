## Purpose

Let users explore and share the same sanitized evidence offline with a browser, a terminal or an external agent.

## ADDED Requirements

### Requirement: Canonical and private snapshot export

Every admitted snapshot SHALL yield a versioned canonical report with stable error and finding codes, rules and engine versions, session identity, execution and connection outcomes, topology, probes, events, observations, findings and explicit omission reasons. A requested export SHALL publish a complete private bundle or report its failure without replacing existing data.

#### Scenario: A cancelled session contains sensitive input

- **WHEN** export follows a controlled cancellation with credentials, profile names, endpoint addresses, terminal escapes or attacker-controlled response text in the inputs
- **THEN** include the available sanitized evidence, completeness and omission markers. Use consistent session-local aliases for sensitive metadata and exclude secrets, unclassified raw logs, control sequences and response content across formats and stderr.

### Requirement: Interactive portable report

HTML SHALL open directly from a single local file, read-only and keyboard accessible, with embedded styles, code and sanitized data. The default view SHALL show the tested outcome, dominant logical path and collapsed findings. Render the shared GitHub Dark palette, distinct text states and neutral focus and confidence.

#### Scenario: Investigate a partial split path

- **WHEN** a recipient selects a stage, expands a finding, follows evidence, filters probes by route/result or searches logs by text/level
- **THEN** one contextual detail area shows linked measurements, source, route, endpoint alias, available timing and limitations. The measured waterfall exposes overlapping attempts and missing durations. Unknown edges are visually distinct.

#### Scenario: Small screen and offline export

- **WHEN** a narrow viewport opens the report without network or Moth
- **THEN** display a vertical path and inline details without page-wide overflow. Desktop uses a horizontal path and side pane. Export JSON reproduces the sanitized embedded report including findings and truncation markers.

#### Scenario: Hostile or large data

- **WHEN** an input contains HTML delimiters, scripts, bidi or terminal controls, or exceeds retention limits
- **THEN** display bounded inert data with explicit omissions, execute only the bundled viewer, and make zero network requests. Label demonstration sessions synthetic.
