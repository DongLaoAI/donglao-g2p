# Releasing (maintainers)

1. Bump `version` in `rust/Cargo.toml` and `CITATION.cff`, date the entry in `CHANGELOG.md`.
2. Work on a branch `release-X.Y.Z`, open a pull request and merge it once CI is green.
3. Tag the merge commit: `git tag vX.Y.Z && git push origin vX.Y.Z`. `.github/workflows/release.yml` checks that the tag matches the
   version, builds the wheels and the sdist, and publishes them with PyPI Trusted Publishing.

Once, before the first release: on pypi.org add a trusted publisher (project `donglaog2p`, owner `DongLaoAI`, repository
`donglao-g2p`, workflow `release.yml`, environment `pypi`) and create the GitHub environment `pypi`.
