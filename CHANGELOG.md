# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## 0.1.0

- First release. It is the StarFive JH7110 Peripheral Component Interconnect (PCI) Express root
  complex as pure logic: the XpressRICH bridge registers, the StarFive glue and physical layer,
  and the bring-up sequence that takes a link from fundamental reset to a working port. It also
  assigns the root port's bus and memory windows. `no_std`, no allocation, no `unsafe` code, and
  one dependency, `pci_configuration_space`, which walks the configuration space a bring-up opens.
- `root_port::configure` returns `Result<Forwarding, ConfigureError>`, so a caller passes a refusal
  on with `?`, and `Forwarding` gives the bus numbers and the memory window decoded.
- Every register offset ends `_REGISTER`, and every constant that covers more than one bit ends
  `_MASK`, so an offset never reads as a value.
- `BroughtUp` reports what the hardware answered through accessors (`is_link_up()`, `link_polls()`,
  `link_status()`, `windows()`), so a value can join the struct without breaking a caller.
- The two sections below record the pre-release work of `0.1.0-pre.2` and `0.1.0-pre.1`, neither of
  which was published.

## 0.1.0-pre.2

- Every register offset ends `_REGISTER`, as the naming rules ask, so an offset never reads as a
  value: for example, `bridge::GENERAL_SETTINGS` is now `bridge::GENERAL_SETTINGS_REGISTER`,
  `glue::LINK_STATUS` is now `glue::LINK_STATUS_REGISTER`, and `root_port::MEMORY_BASE_AND_LIMIT` is
  now `root_port::MEMORY_BASE_AND_LIMIT_REGISTER`. The bridge's interrupt mask register is
  `LOCAL_INTERRUPT_MASK_REGISTER`, its message-signaled interrupt address register is
  `MESSAGE_SIGNALED_INTERRUPT_BUS_ADDRESS_REGISTER`, and the root port's base address registers are
  `ROOT_PORT_BAR0_REGISTER` and `ROOT_PORT_BAR1_REGISTER`, the spelling `pci_configuration_space`
  uses for `BAR0_REGISTER`. The full list is in `bridge`, `glue`, `physical_layer`,
  `general_purpose_input_output` and `root_port`, and none keeps its old name.
- `bridge::LEGACY_INTERRUPTS` is now `bridge::LEGACY_INTERRUPTS_MASK`: it covers four bits, and a
  constant covering several bits ends `_MASK`.
- `BroughtUp`'s fields are private, and each has an accessor (`is_link_up()`, `link_polls()`,
  `link_status()`, `windows()`). The struct reports values read from the hardware, so it can gain a
  value or change how it reads one without breaking a caller.

## 0.1.0-pre.1

- First version.
- `root_port::configure` returns `Result<Forwarding, ConfigureError>`, so a caller can pass a
  refusal on with `?`; `Forwarding` gives the bus numbers and memory window decoded, and
  `ConfigureError::WindowUnusable` names the encoder's refusal as its `source`. The `Configured`
  enum is gone.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
