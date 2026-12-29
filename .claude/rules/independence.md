# Independence

lucena is the base other programs build on. Dependencies go one way: they know lucena, lucena does not know them (`lucena/docs/decisions/0001-scope-and-licence.md`).

## Mandatory

- Every document, comment, test, fixture, identifier, commit message and issue of this repository speaks of lucena in its own terms: chess, its standards, and the libraries lucena itself depends on or compares with.
- A need that comes from a user of lucena is written as a capability of lucena (`lucena/docs/scope.md`), without saying who needs it.
- A conformance suite owned by a user of lucena runs in that user's repository, against lucena.

## Forbidden

- Naming a program, product or repository that uses lucena, or a path into one.
- Reading fixtures, data or code from a user's repository in a test or a build.
- A design choice justified by one user's internals; the reason is stated as a property of lucena.
