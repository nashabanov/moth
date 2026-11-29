## ADDED Requirements

### Requirement: Inspect an isolated diagnostic snapshot

An explicit diagnostics action on a selected revision and interactive diagnose SHALL open the same focused keyboard workspace. Overview SHALL show profile context, execution, connection outcome, elapsed time, a vertical connection path and collapsed findings. Trace, Probes and Logs SHALL expose measured intervals, route/result filters, text/level search, follow and evidence navigation. Display limitations and bounded sanitized log excerpts where available.

#### Scenario: Navigate a failure

- **WHEN** a completed snapshot opens
- **THEN** select the most relevant observed failure, or the first available stage. Show one contextual pane with source, endpoint, route, timings, error, observations and limitations. Findings expand to confidence, supporting and contradicting evidence, alternatives and missing data.

#### Scenario: Live resize and manual scrolling

- **WHEN** probes overlap, new events arrive or terminal width changes
- **THEN** update pending/running stages and elapsed time independently of collection. Keep the selected identity and manual scroll position. At narrow widths Enter opens details in place and Esc restores the previous view and position.

#### Scenario: Terminal capabilities and exit

- **WHEN** running without true color or without a mouse, including a terminal error or cancellation
- **THEN** keep navigation and distinct labelled states readable, restore terminal modes on controlled exit and retain collected results after cancellation. Rerun starts a fresh diagnostic identity after drain.
