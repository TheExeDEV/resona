# Security Policy

## Supported versions

Resona is in early development. Only the latest commit on `main` and the most
recent release receive security fixes.

| Version         | Supported |
|-----------------|-----------|
| `main`          | yes       |
| latest release  | yes       |
| older releases  | no        |

## Reporting a vulnerability

Please **do not** open a public issue for security problems.

Report them privately through GitHub:
**Security → Advisories → Report a vulnerability** on this repository.

Include as much of the following as you can:

- the affected version or commit,
- your operating system and audio backend,
- steps to reproduce, or a proof-of-concept file (for example a crafted
  project, settings or audio file),
- the impact you observed or expect.

You can expect:

- an acknowledgement within **7 days**,
- an assessment and a planned fix date within **30 days**,
- credit in the release notes once the fix ships, unless you prefer to stay
  anonymous.

## Scope

In scope:

- crashes, memory corruption or code execution caused by opening files
  (audio files, projects, `settings.toml`),
- unsafe handling of paths or file writes,
- vulnerabilities in release binaries built by this repository's workflows.

Out of scope:

- issues in third-party dependencies that are already publicly known (please
  report those upstream),
- denial of service that requires local access to change settings on purpose.
