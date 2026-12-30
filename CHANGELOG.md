# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## 0.2.0-pre.1

### Breaking changes

The names round of 2026-12-15 and its rulings of 2026-12-16 (UTC) rename these items. Each caller writes the new name in place of the old one.

- The crate depends on `pci_configuration_space` 0.2.0, whose `ConfigurationAccess` accessors are `read_u32` and `write_u32` and take `&self`; `root_port::configure` takes `&A` in place of `&mut A`, and each caller implements the 0.2.0 trait.
- `root_port::LOCATION` becomes `root_port::ROOT_PORT_LOCATION`, because the constant names the root port's address.
- `root_port::INPUT_OUTPUT_BASE_AND_LIMIT_REGISTER` becomes `root_port::IO_BASE_AND_LIMIT_REGISTER`, and `root_port::INPUT_OUTPUT_CLOSED` becomes `root_port::IO_CLOSED`, because nobody says input and output in a name.
- `bridge::TRANSLATION_SIZE_ORDER_MASK` becomes `bridge::TRANSLATION_SIZE_EXPONENT_MASK`, and `bridge::INBOUND_SIZE_ORDER` becomes `bridge::INBOUND_SIZE_EXPONENT`, because the field holds an exponent rather than an order.
- `physical_layer::OSCILLATOR_GAIN_FINE_TUNE_LEVEL` becomes `physical_layer::OSCILLATOR_GAIN_LEVEL_VALUE`, and `physical_layer::OSCILLATOR_GAIN_FINE_TUNE_SIGNALS` becomes `physical_layer::OSCILLATOR_GAIN_SIGNAL_VALUE`, because the register words already say level and signal and each value adds `_VALUE`.
- `LINK_POLLS` becomes `LINK_POLL_COUNT`, because the constant counts the reads.
- `BroughtUp::link_polls` becomes `BroughtUp::link_poll_count`, and `BroughtUp::windows` becomes `BroughtUp::window_count`, because each accessor answers a count.
- `BringUpError::ClocksAndResets` becomes `BringUpError::ClocksAndResetsNotReleased`, and `BringUpError::Window` becomes `BringUpError::WindowNotExpressible`, because each variant names the fault.
- `bridge::ROOT_PORT_CONFIGURATION` becomes `bridge::ROOT_PORT_CONFIGURATION_OFFSET`, because the constant holds an offset rather than a register.
- `bridge::ROOT_PORT_BAR0_REGISTER` and `ROOT_PORT_BAR1_REGISTER` become `ROOT_PORT_BASE_ADDRESS_REGISTER_0` and `ROOT_PORT_BASE_ADDRESS_REGISTER_1`, because the crate spells the base address register out as `pci_configuration_space` does.
- The `general_purpose_input_output` module becomes `general_purpose_io`, because `io` is the tree's spelling for input and output.
- `SYSTEM_GENERAL_PURPOSE_INPUT_OUTPUT` becomes `SYSTEM_GENERAL_PURPOSE_IO`, on the same ground.
- `Block::GeneralPurposeInputOutput` becomes `Block::GeneralPurposeIo`, on the same ground.
- `general_purpose_io::DRIVE` becomes `OUTPUT_ENABLE_DRIVING`, because it names the output-enable field's value rather than the output word's level.
- `glue::FUNCTIONS` becomes `glue::FUNCTION_COUNT`, because it holds a count.
- `PortNumber::system_top_group_controller_base` becomes `PortNumber::system_top_group_controller_offset_bytes`, because the value is a byte offset into the controller's window.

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
- `BroughtUp` reports what the hardware answered through accessors (`is_link_up()`, `link_poll_count()`,
  `link_status()`, `window_count()`), so a value can join the struct without breaking a caller.
- The two sections below record the pre-release work of `0.1.0-pre.2` and `0.1.0-pre.1`, neither of
  which was published.

## 0.1.0-pre.2

- Every register offset ends `_REGISTER`, as the naming rules ask, so an offset never reads as a
  value: for example, `bridge::GENERAL_SETTINGS` is now `bridge::GENERAL_SETTINGS_REGISTER`,
  `glue::LINK_STATUS` is now `glue::LINK_STATUS_REGISTER`, and `root_port::MEMORY_BASE_AND_LIMIT` is
  now `root_port::MEMORY_BASE_AND_LIMIT_REGISTER`. The bridge's interrupt mask register is
  `LOCAL_INTERRUPT_MASK_REGISTER`, its message-signaled interrupt address register is
  `MESSAGE_SIGNALED_INTERRUPT_BUS_ADDRESS_REGISTER`, and the root port's base address registers are
  `ROOT_PORT_BASE_ADDRESS_REGISTER_0` and `ROOT_PORT_BASE_ADDRESS_REGISTER_1`, the spelling `pci_configuration_space`
  uses for `BAR0_REGISTER`. The full list is in `bridge`, `glue`, `physical_layer`,
  `general_purpose_io` and `root_port`, and none keeps its old name.
- `bridge::LEGACY_INTERRUPTS` is now `bridge::LEGACY_INTERRUPTS_MASK`: it covers four bits, and a
  constant covering several bits ends `_MASK`.
- `BroughtUp`'s fields are private, and each has an accessor (`is_link_up()`, `link_poll_count()`,
  `link_status()`, `window_count()`). The struct reports values read from the hardware, so it can gain a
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
