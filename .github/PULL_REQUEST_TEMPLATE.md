## Summary
<!-- What + why, one paragraph. -->

## Gates (run locally before opening)

- [ ] `make check` green
- [ ] `make test-db` green (touches `crates/dokk-server`)
- [ ] `make server-smoke` green (server flow touched)
- [ ] `make contract` + `contract-check` green (wire/contract touched)
- [ ] `make web-check` green (web touched)

## Change kind
<!-- delete as needed -->

- [ ] new migration (`NNNN_description.sql` — forward-only, never edit landed files)
- [ ] contract slice change (additive-only unless slice version bump + deprecation window)
- [ ] CHANGELOG entry
