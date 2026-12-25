# Tasks

## 1. Recover worker loss

- [x] 1.1 Run failing lifecycle tests for lost workers, late acquisition, cancellation and stale events. Retain ownership until generation-specific confirmation and pass the same tests.
- [x] 1.2 Reproduce tunnel worker death with a synthetic child holding a lock. Implement surviving supervision and verify shutdown cannot succeed until independent release.
- [x] 1.3 Reproduce proxy worker death during startup, service and drain. Implement retry and truthful history, verify listener rebind, snapshot removal and a fresh start. Document explicit recovery.

## 2. Verify system state

- [x] 2.1 Fail a two-runtime test with an occupied lease. Implement authenticated idle checks and test contention, pending restoration, old helpers, idle success and preservation of the serving session.
- [x] 2.2 Fail a same-build setup test after interrupted removal. Repair admission and verify acquisition, normal busy service preservation and repeat uninstall. Document setup guidance.

## 3. Diagnose daemon loss

- [x] 3.1 Crash a private daemon leaving both socket and lock. Confirm the misleading diagnostic, fix passive lookup and verify empty stdout, unknown state guidance, unchanged files and explicit start recovery.

## 4. Qualify the candidate

- [x] 4.1 Run cargo fmt --check, cargo build --locked, cargo test --locked and strict OpenSpec validation. Record results for the tested commit.
- [ ] 4.2 Run isolated macOS CI with bounded worker kills, two runtimes and interrupted removal. Record commands, OS, engine, trigger, process exit, interface, routes, DNS, helper state and teardown against baseline. Keep unobserved cases unverified.
- [ ] 4.3 After the fixes pass, tag v0.1.0-rc.3 and verify CI, archive checksums, installation, launch and cleanup against its SHA. Preserve a sanitized report.
- [ ] 4.4 Pin both Homebrew formulas to the tested source revision in a separate commit. Verify cold and stale-cache installations against that SHA using disposable refs. Leave the stable tag absent.
