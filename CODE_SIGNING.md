# Code signing policy

**Status: not signed yet.** We want to apply to SignPath Foundation. Until a release says that it is signed, its Windows file has no signature.

Once the project is accepted, this applies to every signed release:

> Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

Windows then shows SignPath Foundation as the publisher.

## What is signed

Only `RiseOfFighters-windows.exe`, and only when GitHub has built it from this repository with the workflow [Release builds](.github/workflows/release.yml). Files built on a private computer are never signed.

## Who does what

- Committers and reviewers: [pankajyadav-blitz](https://github.com/pankajyadav-blitz)
- Approvers: [pankajyadav-blitz](https://github.com/pankajyadav-blitz)

Changes from anybody else are reviewed before they are merged. Every signature is approved by hand. Everybody in this list uses two-factor sign-in at GitHub and at SignPath.

## Privacy policy

See [PRIVACY.md](PRIVACY.md). At every start the game asks GitHub once for the number of the newest version. Otherwise it sends nothing to other computers unless you choose to play with friends. Only when you have typed a team word, it also leaves encrypted notes at ntfy.sh, which has its [own privacy policy](https://docs.ntfy.sh/privacy/).

## Something wrong?

If a signed file does something it should not, open an issue on GitHub, or write to SignPath at support@signpath.io.
