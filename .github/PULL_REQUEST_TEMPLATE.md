## What changes, and why

## Checklist

- [ ] Test first: a test that failed for the right reason before the change, and passes now.
- [ ] The lines this pull request adds or changes are at least 95% covered (the `coverage` check).
- [ ] The repo's line coverage did not fall. If it rose, `.github/coverage-floor` is raised to the new figure (one decimal place, rounded down) in this pull request. It is never lowered.
- [ ] `cargo test --workspace` passes, and `cargo clippy` shows no new warnings.
- [ ] If a speed or size claim is made, a measurement backs it (the benchmark runs are separate: see CONTRIBUTING.md).
