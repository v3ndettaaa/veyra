# Release notes

When the user asks for a push, summarize the user-visible changes in English in the
`## Unreleased` section of `CHANGELOG.md` before committing. Keep entries short,
include the relevant UI paths and mention optional dependencies or migration steps.
Preserve existing unreleased entries.

When the user asks for a release, move those entries into a new `## vX.Y.Z` section
below an empty `## Unreleased`. Match the Cargo workspace version, lockfile and
AUR package version. Run `python3 scripts/release_notes.py vX.Y.Z` to review
the release body. Keep download links in the generator so filenames stay consistent
with the packaging workflow. Only publish a tag when the user requests a release.
