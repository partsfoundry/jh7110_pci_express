//! **The bring-up sequence** over an injected register bus, in the order NetBSD's
//! `jh7110_pcie.c` (revision 1.3) uses: its `jh7110_pcie_host_init`, then its
//! `jh7110_pcie_atr_init`.

use crate::{Port, PortNumber, Window, bridge, general_purpose_input_output, glue, physical_layer};

/// **The five windows a bring-up writes.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Block {
    /// The port's bridge window, [`Port::bridge`].
    Bridge,
    /// [`crate::SYSTEM_TOP_GROUP_CONTROLLER`].
    SystemTopGroupController,
    /// The port's PHY window, [`PortNumber::physical_layer_physical_address`].
    PhysicalLayer,
    /// [`crate::SYSTEM_CONTROLLER`].
    SystemController,
    /// [`crate::SYSTEM_GENERAL_PURPOSE_INPUT_OUTPUT`].
    GeneralPurposeInputOutput,
}

/// **What a bring-up needs from its caller**: 32-bit register access in each [`Block`], a delay,
/// and the port's clocks and resets.
pub trait Registers {
    /// Read the word at `offset` bytes into `block`.
    fn read(&mut self, block: Block, offset: u32) -> u32;
    /// Write the word at `offset` bytes into `block`.
    fn write(&mut self, block: Block, offset: u32, value: u32);
    /// Wait at least `milliseconds`.
    fn wait_milliseconds(&mut self, milliseconds: u32);
    /// Turn on the port's clocks and release its resets (see
    /// `jh7110_clock_and_reset::PCI_EXPRESS_SYSTEM_BRING_UP` then `PCI_EXPRESS_SYSTEM_TOP_GROUP_BRING_UP`), answering whether every reset released.
    fn enable_clocks_and_resets(&mut self, port: PortNumber) -> bool;
}

/// How long `PERST#` is held after power and clocks are stable (`T_PVPERL`, PCI Express card
/// electromechanical specification 2.0, table 2-4), which OpenBSD's `stfpcie.c` (revision 1.4) and
/// NetBSD's `jh7110_pcie.c` both wait; and how long software waits after releasing it before the
/// first configuration request, which PCI Express base specification section 6.6.1 sets at 100
/// milliseconds after a conventional reset for a link at 5.0 gigatransfers a second or slower.
#[doc(alias = "T_PVPERL")]
pub const RESET_HOLD_MILLISECONDS: u32 = 100;
/// How many times the bring-up reads the link status: 100, as OpenBSD's `stfpcie.c` and NetBSD's
/// `jh7110_pcie.c` both poll. No specification fixes this budget; it is a software timeout.
pub const LINK_POLLS: u32 = 100;
/// How long between link status reads: 1 millisecond, the `delay(1000)` in OpenBSD's and NetBSD's
/// polling loops, so the whole budget is about 100 milliseconds.
pub const LINK_POLL_INTERVAL_MILLISECONDS: u32 = 1;

/// What [`bring_up`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BroughtUp {
    // Whether the data link came up.
    link_up: bool,
    // How many link status reads it took.
    link_polls: u32,
    // The last link status word read.
    link_status: u32,
    // How many outbound translation entries were programmed.
    windows: u32,
}

impl BroughtUp {
    /// Whether the data link came up within [`LINK_POLLS`] reads.
    #[must_use]
    pub const fn is_link_up(&self) -> bool {
        self.link_up
    }

    /// How many reads it took, or [`LINK_POLLS`] when it never came up.
    #[must_use]
    pub const fn link_polls(&self) -> u32 {
        self.link_polls
    }

    /// The last link status word read.
    #[must_use]
    pub const fn link_status(&self) -> u32 {
        self.link_status
    }

    /// How many outbound translation entries were programmed: configuration, 32-bit memory, and
    /// prefetchable memory when the port has it.
    #[must_use]
    pub const fn windows(&self) -> u32 {
        self.windows
    }
}

/// Why [`bring_up`] stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BringUpError {
    /// A reset did not release.
    ClocksAndResets,
    /// The port's `PERST#` pin is not below [`general_purpose_input_output::PINS`].
    #[non_exhaustive]
    ResetPinOutOfRange {
        /// The pin the port named.
        pin: u32,
    },
    /// A window cannot be expressed as a translation entry.
    #[non_exhaustive]
    Window {
        /// The outbound translation entry: 0 configuration, 1 32-bit memory, 2 prefetchable memory.
        index: u32,
        /// Why the encoder refused it.
        source: bridge::Error,
    },
}

impl core::fmt::Display for BringUpError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ClocksAndResets => formatter.write_str("a reset of the port did not release"),
            Self::ResetPinOutOfRange { pin } => write!(
                formatter,
                "reset pin {pin} is past the 64 pins of the system pin controller"
            ),
            Self::Window { index, .. } => write!(
                formatter,
                "outbound translation entry {index} cannot hold its window"
            ),
        }
    }
}

impl core::error::Error for BringUpError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::ClocksAndResets | Self::ResetPinOutOfRange { .. } => None,
            Self::Window { source, .. } => Some(source),
        }
    }
}

fn update(registers: &mut dyn Registers, block: Block, offset: u32, mask: u32, value: u32) {
    let before = registers.read(block, offset);
    registers.write(block, offset, (before & !mask) | (value & mask));
}

fn drive_reset_pin(registers: &mut dyn Registers, pin: u32, asserted: bool) {
    use general_purpose_input_output as gpio;
    let (word, shift) = gpio::word_and_shift(pin);
    let level = if asserted { gpio::LOW } else { gpio::HIGH };
    update(
        registers,
        Block::GeneralPurposeInputOutput,
        gpio::OUTPUT_REGISTER + word,
        gpio::OUTPUT_MASK << shift,
        level << shift,
    );
    update(
        registers,
        Block::GeneralPurposeInputOutput,
        gpio::OUTPUT_ENABLE_REGISTER + word,
        gpio::OUTPUT_ENABLE_MASK << shift,
        gpio::DRIVE << shift,
    );
}

/// **Bring `port` up**, in the order NetBSD's `jh7110_pcie_host_init` and `jh7110_pcie_atr_init`
/// use: PHY mode, glue, clocks and resets, `PERST#` asserted, functions 1 to 3 disabled, the
/// bridge made a root port, `PERST#` released, the link polled, the outbound windows, then the
/// inbound window. Within the root port step, latency tolerance reporting is turned off before
/// the 64-bit prefetch bit is set, as FreeBSD orders the two; NetBSD and OpenBSD set the bit first,
/// and the two writes touch different words.
///
/// A link that never comes up is reported in [`BroughtUp::is_link_up`] rather than as a failure, as
/// OpenBSD's `stfpcie_attach` carries on past it: the root port itself still answers at
/// `00:00.0`. The windows are programmed either way, as OpenBSD does; NetBSD skips
/// `jh7110_pcie_atr_init` when the link is down. Refuses a `PERST#` pin past the controller's 64
/// pins and a window no translation entry can express before its first write, and after that only
/// a reset that does not release.
///
/// # Errors
///
/// [`BringUpError::ResetPinOutOfRange`], [`BringUpError::ClocksAndResets`] and
/// [`BringUpError::Window`], above.
pub fn bring_up(registers: &mut dyn Registers, port: &Port) -> Result<BroughtUp, BringUpError> {
    if let Some(pin) = port.reset_pin
        && pin >= general_purpose_input_output::PINS
    {
        return Err(BringUpError::ResetPinOutOfRange { pin });
    }
    let entries = translation_entries(port)?;
    let glue_base = port.number.system_top_group_controller_base();
    physical_layer_into_pci_express_mode(registers, port.number);
    glue_as_root_port(registers, glue_base);
    if !registers.enable_clocks_and_resets(port.number) {
        return Err(BringUpError::ClocksAndResets);
    }
    if let Some(pin) = port.reset_pin {
        drive_reset_pin(registers, pin, true);
    }
    disable_functions_one_to_three(registers, glue_base);
    bridge_as_root_port(registers);
    registers.wait_milliseconds(RESET_HOLD_MILLISECONDS);
    if let Some(pin) = port.reset_pin {
        drive_reset_pin(registers, pin, false);
    }
    registers.wait_milliseconds(RESET_HOLD_MILLISECONDS);
    let (link_up, link_polls, link_status) = poll_link(registers, glue_base);
    let windows = program_windows(registers, &entries);
    open_inbound_window(registers);
    Ok(BroughtUp {
        link_up,
        link_polls,
        link_status,
        windows,
    })
}

/// The PHY's tuning on both ports; port 0 also leaves USB 3 mode. Port 1's tree node names no
/// system controller words, so only the tuning applies to it.
fn physical_layer_into_pci_express_mode(registers: &mut dyn Registers, number: PortNumber) {
    registers.write(
        Block::PhysicalLayer,
        physical_layer::OSCILLATOR_GAIN_LEVEL_REGISTER,
        physical_layer::OSCILLATOR_GAIN_FINE_TUNE_LEVEL,
    );
    registers.write(
        Block::PhysicalLayer,
        physical_layer::OSCILLATOR_GAIN_TUNE_SIGNAL_REGISTER,
        physical_layer::OSCILLATOR_GAIN_FINE_TUNE_SIGNALS,
    );
    if number == PortNumber::Zero {
        let top_group = Block::SystemTopGroupController;
        update(
            registers,
            top_group,
            physical_layer::MODE_REGISTER,
            physical_layer::MODE_MASK,
            0,
        );
        update(
            registers,
            top_group,
            physical_layer::USB_SELECT_REGISTER,
            physical_layer::USB3_BUS_WIDTH_MASK,
            physical_layer::USB3_BUS_WIDTH,
        );
        update(
            registers,
            top_group,
            physical_layer::USB_SELECT_REGISTER,
            physical_layer::USB3_PHYSICAL_LAYER_ENABLE,
            0,
        );
        update(
            registers,
            Block::SystemController,
            physical_layer::CONNECT_REGISTER,
            physical_layer::USB_POWER_DOWN_RESET_SPLIT,
            0,
        );
        update(
            registers,
            Block::PhysicalLayer,
            physical_layer::PHASE_LOCKED_LOOP_CONTROL_REGISTER,
            physical_layer::USB3_PHYSICAL_LAYER_ENABLE,
            0,
        );
    }
}

/// The glue: root port rather than endpoint, reference clock source 2, `CLKREQ#` asserted.
fn glue_as_root_port(registers: &mut dyn Registers, glue_base: u32) {
    let top_group = Block::SystemTopGroupController;
    update(
        registers,
        top_group,
        glue_base + glue::ROOT_PORT_REGISTER,
        glue::ROOT_PORT_NOT_ENDPOINT,
        glue::ROOT_PORT_NOT_ENDPOINT,
    );
    update(
        registers,
        top_group,
        glue_base + glue::WRITE_CHANNEL_REGISTER,
        glue::REFERENCE_CLOCK_SOURCE_MASK,
        glue::REFERENCE_CLOCK_SOURCE,
    );
    update(
        registers,
        top_group,
        glue_base + glue::WRITE_CHANNEL_REGISTER,
        glue::CLOCK_REQUEST,
        glue::CLOCK_REQUEST,
    );
}

/// Functions 1 to 3 disabled through each one's select, then both selects back to function 0.
fn disable_functions_one_to_three(registers: &mut dyn Registers, glue_base: u32) {
    let top_group = Block::SystemTopGroupController;
    for function in 1..glue::FUNCTIONS {
        update(
            registers,
            top_group,
            glue_base + glue::READ_CHANNEL_REGISTER,
            glue::READ_CHANNEL_MASK,
            function << glue::READ_CHANNEL_FUNCTION_SHIFT,
        );
        update(
            registers,
            top_group,
            glue_base + glue::WRITE_CHANNEL_REGISTER,
            glue::WRITE_CHANNEL_MASK,
            function << glue::WRITE_CHANNEL_FUNCTION_SHIFT,
        );
        update(
            registers,
            Block::Bridge,
            bridge::MISCELLANEOUS_REGISTER,
            bridge::PHYSICAL_FUNCTION_DISABLE,
            bridge::PHYSICAL_FUNCTION_DISABLE,
        );
    }
    update(
        registers,
        top_group,
        glue_base + glue::READ_CHANNEL_REGISTER,
        glue::READ_CHANNEL_MASK,
        0,
    );
    update(
        registers,
        top_group,
        glue_base + glue::WRITE_CHANNEL_REGISTER,
        glue::WRITE_CHANNEL_MASK,
        0,
    );
}

/// The bridge made a root port: enabled, base address registers zero, the bridge class, latency
/// tolerance reporting (LTR) reception off, 64-bit prefetchable windows.
fn bridge_as_root_port(registers: &mut dyn Registers) {
    update(
        registers,
        Block::Bridge,
        bridge::GENERAL_SETTINGS_REGISTER,
        bridge::ROOT_PORT_ENABLE,
        bridge::ROOT_PORT_ENABLE,
    );
    registers.write(Block::Bridge, bridge::ROOT_PORT_BAR0_REGISTER, 0);
    registers.write(Block::Bridge, bridge::ROOT_PORT_BAR1_REGISTER, 0);
    update(
        registers,
        Block::Bridge,
        bridge::ID_CLASS_AND_REVISION_REGISTER,
        !bridge::REVISION_MASK,
        bridge::CLASS_PCI_TO_PCI_BRIDGE,
    );
    update(
        registers,
        Block::Bridge,
        bridge::MESSAGE_RECEPTION_REGISTER,
        bridge::LATENCY_TOLERANCE_REPORTING_RECEPTION,
        0,
    );
    update(
        registers,
        Block::Bridge,
        bridge::WINDOW_CAPABILITIES_REGISTER,
        bridge::PREFETCH_WINDOW_64_BIT,
        bridge::PREFETCH_WINDOW_64_BIT,
    );
}

/// Up to [`LINK_POLLS`] reads of the link status, [`LINK_POLL_INTERVAL_MILLISECONDS`] apart:
/// whether it came up, how many reads, and the last word.
fn poll_link(registers: &mut dyn Registers, glue_base: u32) -> (bool, u32, u32) {
    let top_group = Block::SystemTopGroupController;
    let mut link_polls = 0;
    let mut link_status = 0;
    let mut link_up = false;
    while link_polls < LINK_POLLS {
        link_status = registers.read(top_group, glue_base + glue::LINK_STATUS_REGISTER);
        link_polls += 1;
        if link_status & glue::DATA_LINK_ACTIVE != 0 {
            link_up = true;
            break;
        }
        registers.wait_milliseconds(LINK_POLL_INTERVAL_MILLISECONDS);
    }
    (link_up, link_polls, link_status)
}

/// One outbound translation entry's five `(offset, value)` words.
type Entry = [(u32, u32); 5];

/// Translation entries 0 (configuration), 1 (32-bit memory) and 2 (prefetchable memory, when the
/// port has it), encoded before the first write so that a refused window leaves the port as it was.
fn translation_entries(port: &Port) -> Result<[Option<Entry>; 3], BringUpError> {
    let encode = |index: u32, window: Window, pci: u64| {
        bridge::outbound_window(index, window.physical_address, pci, window.size_bytes)
            .map_err(|source| BringUpError::Window { index, source })
    };
    let prefetch = match port.prefetch_memory {
        Some(window) => Some(encode(2, window, window.physical_address)?),
        None => None,
    };
    Ok([
        Some(encode(0, port.configuration, 0)?),
        Some(encode(
            1,
            port.memory_32_bit,
            port.memory_32_bit.physical_address,
        )?),
        prefetch,
    ])
}

/// The words of each translation entry that is present, in order; how many entries were programmed.
fn program_windows(registers: &mut dyn Registers, entries: &[Option<Entry>; 3]) -> u32 {
    let mut windows = 0;
    for entry in entries.iter().flatten() {
        for &(offset, value) in entry {
            registers.write(Block::Bridge, offset, value);
        }
        windows += 1;
    }
    windows
}

/// Inbound entry 0 opened over the first 2^38 bytes of bus addresses, so a device's direct memory
/// access reaches memory: the size field replaced in what the entry holds, then source address 0, in
/// the order NetBSD's `jh7110_pcie_atr_init` and FreeBSD's `jh7110_pcie_set_atr` write them.
///
/// Those two drivers OR the size in without clearing the field. A field that already holds `0x1d`
/// (2^30 bytes) then reads `0x3d`, which is 2^62. The field is cleared first here, as `PolarFire`'s
/// `pf_pcie.c` writes the whole word. The enable bit stays as the entry holds it, so the entry has
/// to be enabled already, as it does for both BSD drivers.
fn open_inbound_window(registers: &mut dyn Registers) {
    let source = registers.read(Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER);
    registers.write(
        Block::Bridge,
        bridge::INBOUND_SOURCE_LOW_REGISTER,
        (source & !bridge::TRANSLATION_SIZE_ORDER_MASK) | bridge::INBOUND_SIZE_ORDER,
    );
    registers.write(Block::Bridge, bridge::INBOUND_SOURCE_HIGH_REGISTER, 0);
}
