# Release notes

When the user asks for a push, summarize the user-visible changes in English in the
`## Unreleased` section of `CHANGELOG.md` before committing. Keep entries short,
include the relevant UI paths and mention optional dependencies or migration steps.
Preserve existing unreleased entries.

Treat a request to push a specific version as a request to publish its GitHub
Release as well. Expand a two-part version like 2.1 to 2.1.0. Push the matching
tag and verify the release notes and download assets after the workflow finishes.
For a push without a version, publish a tag only if a release is requested.

When preparing a release, move those entries into a new `## vX.Y.Z` section
below an empty `## Unreleased`. Match the Cargo workspace version, lockfile and
AUR package version. Run `python3 scripts/release_notes.py vX.Y.Z` to review
the release body. Keep download links in the generator so filenames stay consistent
with the packaging workflow.
