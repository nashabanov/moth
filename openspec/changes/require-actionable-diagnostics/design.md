## Context

The named-profile save path already attaches a TOML span to share-link errors. Its TOML decoder maps syntax and schema errors to InvalidLine, defaulting to line one when the parser supplies no span. The file branch maps path checks, reads and Xray endpoint validation to the same help text. A user who fixes permissions can therefore receive identical advice for invalid JSON.

## Goals / Non-Goals

Make the diagnosis at the boundary that understands the failure. Keep parser acceptance, lifecycle decisions, catalog transactions, exit codes and versioned output formats compatible. The concurrent VLESS/Trojan matrix proposal owns protocol support. Diagnostic hints must follow the matrix in effect.

## Decisions

- Classify errors in the owning crate. Keep TOML spans and link parameter constraints in moth-profiles and JSON syntax positions and inbound rules in moth-xray. Attach the outer file-field line when importing a JSON error. Use optional positions so a missing span cannot produce a fictitious line one.
- Carry only safe reason variants, schema labels and numeric positions across boundaries that currently discard them. Map those facts to concise English at the existing display boundary. Passing through a library error string risks quoting a source excerpt or private path. A new workspace-wide error framework would also couple unrelated parsers.
- Collect independent link errors once the protocol and transport are known. Stop dependent checks when malformed input makes their interpretation unreliable. Reuse the active validator's accepted choices so a suggestion stays valid as support changes.
- Render operating failures from the evidence already available to the caller. For example, a lost reply warrants a status check. Keep failure categories in persisted events and derive safe guidance from them when displaying history.

## Risks / Trade-offs

A parser may supply only an offset or a broad syntax category. Use the reliable position and narrowest justified check. For recognized cases such as an unclosed table header, test a targeted hint with a synthetic fixture. Test hostile unknown keys as well as hostile values because either can appear in upstream error strings.

## Migration Plan

Introduce the richer error at each producer alongside its consumer, retaining existing coarse classifications for callers that rely on them. Existing catalogs and historical records require no rewrite.
