//! **The root port's bus numbers and forwarding windows**, written through configuration space
//! once the bridge decodes it.
//!
//! On a machine whose firmware enumerates PCI, the root port arrives with its buses and windows
//! set. On the JH7110 nothing has run before the kernel, so the root port at `00:00.0` reads zero
//! bus numbers and forwards nothing, and the function behind it at bus 1 is invisible until
//! [`configure`] runs.

use pci_configuration_space::{
    BUS_NUMBERS_REGISTER, BusDeviceFunction, COMMAND_BUS_MASTER_ENABLE,
    COMMAND_MEMORY_SPACE_ENABLE, ConfigurationAccess, HEADER_TYPE_BRIDGE, Register,
    VENDOR_ID_REGISTER, header_type,
};

use crate::Window;

/// The root port's address: bus 0, device 0, function 0.
pub const LOCATION: BusDeviceFunction = match BusDeviceFunction::new(0, 0, 0) {
    Ok(location) => location,
    Err(_) => panic!("device 0, function 0 is in range"),
};

/// The bus [`configure`] puts behind the root port.
pub const SECONDARY_BUS: u8 = 1;

/// The type 1 header's I/O base and limit word (the high half is the secondary status). The aliases
/// on this and the next four words are OpenBSD's, from `sys/dev/pci/ppbreg.h` (revision 1.6).
#[doc(alias = "PPB_REG_IOSTATUS")]
pub const INPUT_OUTPUT_BASE_AND_LIMIT: Register<u32> = Register::new(0x1c);
/// The type 1 header's memory base and limit word.
#[doc(alias = "PPB_REG_MEM")]
pub const MEMORY_BASE_AND_LIMIT: Register<u32> = Register::new(0x20);
/// The type 1 header's prefetchable memory base and limit word.
#[doc(alias = "PPB_REG_PREFMEM")]
pub const PREFETCH_BASE_AND_LIMIT: Register<u32> = Register::new(0x24);
/// The type 1 header's prefetchable memory base, bits 63:32.
#[doc(alias = "PPB_REG_PREFBASE_HI32")]
pub const PREFETCH_BASE_UPPER_32_BITS: Register<u32> = Register::new(0x28);
/// The type 1 header's prefetchable memory limit, bits 63:32.
#[doc(alias = "PPB_REG_PREFLIM_HI32")]
pub const PREFETCH_LIMIT_UPPER_32_BITS: Register<u32> = Register::new(0x2c);

/// The command word and the status word above it, read and written as one dword. The crate's own
/// `COMMAND_REGISTER` is the command word alone, and a word write would read the status half back and
/// write it, which clears every status bit that is set. A dword write of the command with the status
/// half zero clears nothing, as the status bits clear on a one.
const COMMAND_AND_STATUS: Register<u32> = Register::new(0x04);

/// A base above its limit, which forwards nothing: base `0xf0`, limit `0x00` in the I/O word.
/// The secondary status half is written zero, which clears nothing, as its bits clear on a one.
pub const INPUT_OUTPUT_CLOSED: u32 = 0x0000_00f0;
/// A base above its limit for the prefetchable word: with both upper words zero, the base
/// `0x0_fff0_0000` lies above the limit `0x0_000f_ffff`.
pub const PREFETCH_CLOSED: u32 = 0x0000_fff0;

/// Why [`memory_base_and_limit`] refused a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The window is empty.
    Empty,
    /// The window ends above 4 GiB, past what the 32-bit word can express.
    EndsAboveFourGibibytes,
    /// The base or the size is not a multiple of the 1 MiB granule the word counts in.
    NotAligned,
}

impl core::fmt::Display for Error {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "memory window is empty",
            Self::EndsAboveFourGibibytes => "memory window ends above 4 GiB",
            Self::NotAligned => "memory window is not aligned to the 1 MiB granule",
        })
    }
}

impl core::error::Error for Error {}

/// **The memory base and limit word that forwards exactly `window`**, or why it cannot: the window
/// is empty ([`Error::Empty`]), ends above 4 GiB ([`Error::EndsAboveFourGibibytes`]), or is not
/// aligned to the 1 MiB granule the word counts in ([`Error::NotAligned`]).
///
/// # Errors
///
/// [`Error::Empty`], [`Error::EndsAboveFourGibibytes`] and [`Error::NotAligned`], above, checked
/// in that order.
pub const fn memory_base_and_limit(window: Window) -> Result<u32, Error> {
    const GRANULE: u64 = 0x10_0000;
    let base = window.physical_address;
    if window.size_bytes == 0 {
        return Err(Error::Empty);
    }
    let end = match base.checked_add(window.size_bytes) {
        Some(end) if end <= 0x1_0000_0000 => end,
        _ => return Err(Error::EndsAboveFourGibibytes),
    };
    if !base.is_multiple_of(GRANULE) || !window.size_bytes.is_multiple_of(GRANULE) {
        return Err(Error::NotAligned);
    }
    let last = end - 1;
    Ok((((last >> 16) as u32 & 0xfff0) << 16) | ((base >> 16) as u32 & 0xfff0))
}

/// **The bus numbers word**: primary 0, secondary and subordinate [`SECONDARY_BUS`], keeping the
/// secondary latency timer the port reported.
#[must_use]
pub const fn bus_numbers(before: u32) -> u32 {
    (before & 0xff00_0000) | ((SECONDARY_BUS as u32) << 16) | ((SECONDARY_BUS as u32) << 8)
}

/// What [`configure`] found and wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Configured {
    /// The port now forwards bus [`SECONDARY_BUS`] and the memory window.
    Forwarding {
        /// The bus numbers word as read back.
        bus_numbers: u32,
        /// The memory base and limit word as read back.
        memory_base_and_limit: u32,
    },
    /// `00:00.0` answered no vendor: configuration space is not decoding.
    Absent,
    /// `00:00.0` is not a type 1 header, so it is not the root port this driver configures.
    NotABridge {
        /// The header type, multifunction bit masked.
        header_type: u8,
    },
    /// The memory window cannot be expressed in the 32-bit memory base and limit word.
    WindowUnusable,
}

/// **Configure the root port to forward bus [`SECONDARY_BUS`] and `memory`**, through `access`,
/// the caller's way into configuration space.
///
/// Writes the bus numbers, the memory window, closes the I/O window and the prefetchable window in
/// all 64 bits, and turns on memory decoding and bus mastering, so the base address registers the
/// kernel places behind it are reachable and the controller behind it can reach memory. Idempotent.
pub fn configure<A: ConfigurationAccess + ?Sized>(access: &mut A, memory: Window) -> Configured {
    if access.read32(LOCATION, VENDOR_ID_REGISTER) & 0xffff == 0xffff {
        return Configured::Absent;
    }
    let header_type = header_type(LOCATION, access);
    if header_type != HEADER_TYPE_BRIDGE {
        return Configured::NotABridge { header_type };
    }
    let Ok(memory_word) = memory_base_and_limit(memory) else {
        return Configured::WindowUnusable;
    };
    let before = access.read32(LOCATION, BUS_NUMBERS_REGISTER);
    access.write32(LOCATION, BUS_NUMBERS_REGISTER, bus_numbers(before));
    access.write32(LOCATION, MEMORY_BASE_AND_LIMIT, memory_word);
    access.write32(LOCATION, INPUT_OUTPUT_BASE_AND_LIMIT, INPUT_OUTPUT_CLOSED);
    access.write32(LOCATION, PREFETCH_BASE_AND_LIMIT, PREFETCH_CLOSED);
    access.write32(LOCATION, PREFETCH_BASE_UPPER_32_BITS, 0);
    access.write32(LOCATION, PREFETCH_LIMIT_UPPER_32_BITS, 0);
    let command = access.read32(LOCATION, COMMAND_AND_STATUS) & 0xffff;
    access.write32(
        LOCATION,
        COMMAND_AND_STATUS,
        command | u32::from(COMMAND_MEMORY_SPACE_ENABLE | COMMAND_BUS_MASTER_ENABLE),
    );
    Configured::Forwarding {
        bus_numbers: access.read32(LOCATION, BUS_NUMBERS_REGISTER),
        memory_base_and_limit: access.read32(LOCATION, MEMORY_BASE_AND_LIMIT),
    }
}
