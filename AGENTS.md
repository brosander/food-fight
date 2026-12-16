# Repository instructions

- Use GPT-6.3 Astra for coding tasks. If it is unavailable, tell Bryan before switching models.
- Use Rust unless there is a strong technical reason not to. Explain exceptions. Read the relevant README and nested AGENTS.md before editing; match the existing style and avoid unrelated reformatting.
- Update the README in the same PR when behavior, contracts, or usage change.
- Keep comments minimal. Add one when the code and Git history do not sufficiently explain why a decision was made.
- Test all nontrivial logic and add regression tests for fixes. Verify game changes at the native player entry point; exercise controller paths with synthetic inputs where practical, and distinguish software smoke from physical Steam Deck verification.
- On pull requests, run rustfmt, the relevant tests, and strict Clippy (`-D warnings -D clippy::all -D clippy::nursery`). Do not enable the pedantic group by default. Run applicable dependency-policy checks once configured.
- Track all work in GitHub issues. Reuse or open an issue before starting, use a review branch, link the issue in the PR, and record what passed and what could not be verified.
- Finish one issue at a time: validate, merge after all applicable gates pass and with explicit merge authorization for this repository, and verify issue closure before starting the next, unless Bryan asks to pause or reprioritize.
- For graphics, gameplay, controls, or other player-facing changes, deliver the exact Steam Deck PR artifact after the applicable gates pass. Wait for Bryan to actually playtest that build and explicitly approve merging the reviewed PR. A green CI run or permissions for a different PR cannot substitute for his go-ahead. Gate-only PR #3 has separate authorization to merge once its own required checks and Deck artifact are verified; do not generalize that approval.
- The existing repository is public. Do not publish packages, release builds, deploy, change visibility, or add generated assets to an unapproved branch. Ask before external actions unless already authorized.
- After verifying that the current issue is merged and closed, automatically start the next approved backlog issue in order. If an issue is blocked, stop and report the blocker.
- Keep Rust/Bevy and the native, controller-first one-to-four-player game. Run pinned build, dependency, native-smoke and per-file coverage gates. Compare the exact reviewed head and current target again before merging; a stale or failing gate is not approval.
