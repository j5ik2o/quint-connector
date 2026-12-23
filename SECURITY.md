# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| The latest commit on the `main` branch | Yes |
| 0.1.0 | Yes |

## Reporting a Vulnerability

Report vulnerabilities only through GitHub's
[Private Vulnerability Reporting](https://github.com/j5ik2o/quint-connector/security/advisories/new)
(the "Report a vulnerability" button on the Security tab).

Do not disclose vulnerabilities in public issues, pull requests, or Discussions.

Please include:

- The affected crate, version or commit, and the enabled features.
- Steps to reproduce, or minimal code that triggers the issue.
- The impact, for example memory safety, a denial of service through a panic,
  or a soundness problem in the replay decision.

## Response

This project is maintained by an individual, so responses are best effort. We
aim to acknowledge reports within 7 days.

## Disclosure

We follow coordinated disclosure. Please keep the details private until a fix
is available, as a guideline for up to 90 days from the report. After a fix, we publish a
GitHub Security Advisory. We credit reporters in the advisory if they wish.

## Out of Scope

- Misuse of the library in a user's application.
- Vulnerabilities that exist only in a dependency. Please report these to the
  upstream project.
- Halts caused by reaching intended resource limits.

## Bug Bounty

There is no bug bounty program.
