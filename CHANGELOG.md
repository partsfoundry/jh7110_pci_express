# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## 0.1.0-pre.1

- First version.
- `root_port::configure` returns `Result<Forwarding, ConfigureError>`, so a caller can pass a
  refusal on with `?`; `Forwarding` gives the bus numbers and memory window decoded, and
  `ConfigureError::WindowUnusable` names the encoder's refusal as its `source`. The `Configured`
  enum is gone.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
