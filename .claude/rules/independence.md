# Independence

judith is the base other programs build on. Dependencies go one way: they know judith, judith does not know them (`docs/decisions/0001-scope-and-licence.md`).

## Mandatory

- Every document, comment, test, fixture, identifier, commit message and issue of this repository speaks of judith in its own terms: chess, its standards, and the libraries judith itself depends on or compares with.
- A need that comes from a user of judith is written as a capability of judith (`docs/scope.md`), without saying who needs it.
- A conformance suite owned by a user of judith runs in that user's repository, against judith.

## Forbidden

- Naming a program, product or repository that uses judith, or a path into one.
- Reading fixtures, data or code from a user's repository in a test or a build.
- A design choice justified by one user's internals; the reason is stated as a property of judith.
