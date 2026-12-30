//! **The root port's bus numbers and forwarding windows**, written through configuration space
//! once the bridge decodes it.
//!
//! On a machine whose firmware enumerates PCI, the root port arrives with its buses and windows
//! set. On the JH7110 nothing has run before the kernel, so the root port at `00:00.0` reads zero
//! bus numbers and forwards nothing, and the function behind it at bus 1 is invisible until
//! [`configure`](crate::root_port::configure) runs.

use pci_configuration_space::{
    BUS_NUMBERS_REGISTER, BusDeviceFunction, COMMAND_BUS_MASTER_ENABLE,
    COMMAND_MEMORY_SPACE_ENABLE, ConfigurationAccess, HEADER_TYPE_BRIDGE, Register,
    VENDOR_ID_REGISTER, header_type,
};

use crate::Window;

/// The root port's address: bus 0, device 0, function 0.
/// Name: ratified 2026-12-16 (UTC).
pub const ROOT_PORT_LOCATION: BusDeviceFunction = match BusDeviceFunction::new(0, 0, 0) {
    Ok(location) => location,
    Err(_) => panic!("device 0, function 0 is in range"),
};

/// The bus [`configure`] puts behind the root port.
/// Name: ratified 2026-12-16 (UTC).
pub const SECONDARY_BUS: u8 = 1;

/// The type 1 header's I/O base and limit word (the high half is the secondary status). The aliases
/// on this and the next four words are OpenBSD's, from `sys/dev/pci/ppbreg.h` (revision 1.6).
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PPB_REG_IOSTATUS")]
pub const IO_BASE_AND_LIMIT_REGISTER: Register<u32> = Register::new(0x1c);
/// The type 1 header's memory base and limit word.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PPB_REG_MEM")]
pub const MEMORY_BASE_AND_LIMIT_REGISTER: Register<u32> = Register::new(0x20);
/// The type 1 header's prefetchable memory base and limit word.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PPB_REG_PREFMEM")]
pub const PREFETCH_BASE_AND_LIMIT_REGISTER: Register<u32> = Register::new(0x24);
/// The type 1 header's prefetchable memory base, bits 63:32.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PPB_REG_PREFBASE_HI32")]
pub const PREFETCH_BASE_UPPER_32_BITS_REGISTER: Register<u32> = Register::new(0x28);
/// The type 1 header's prefetchable memory limit, bits 63:32.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PPB_REG_PREFLIM_HI32")]
pub const PREFETCH_LIMIT_UPPER_32_BITS_REGISTER: Register<u32> = Register::new(0x2c);

/// The command word and the status word above it, read and written as one dword. The crate's own
/// `COMMAND_REGISTER` is the command word alone, and a word write would read the status half back and
/// write it, which clears every status bit that is set. A dword write of the command with the status
/// half zero clears nothing, as the status bits clear on a one.
const COMMAND_AND_STATUS_REGISTER: Register<u32> = Register::new(0x04);

/// A base above its limit, which forwards nothing: base `0xf0`, limit `0x00` in the I/O word.
/// The secondary status half is written zero, which clears nothing, as its bits clear on a one.
/// Name: ratified 2026-12-16 (UTC).
pub const IO_CLOSED: u32 = 0x0000_00f0;
/// A base above its limit for the prefetchable word: with both upper words zero, the base
/// `0x0_fff0_0000` lies above the limit `0x0_000f_ffff`.
/// Name: ratified 2026-12-16 (UTC).
pub const PREFETCH_CLOSED: u32 = 0x0000_fff0;

/// Why [`memory_base_and_limit`] refused a window.
/// Name: ratified 2026-12-16 (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The window is empty.
    /// Name: ratified 2026-12-16 (UTC).
    Empty,
    /// The window ends above 4 GiB, past what the 32-bit word can express.
    /// Name: ratified 2026-12-16 (UTC).
    EndsAboveFourGibibytes,
    /// The base or the size is not a multiple of the 1 MiB granule the word counts in.
    /// Name: ratified 2026-12-16 (UTC).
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
/// Name: ratified 2026-12-16 (UTC).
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

/// The window a memory base and limit word forwards, as a bridge reads it.
pub(crate) const fn memory_window(word: u32) -> Window {
    let base = ((word & 0xfff0) as u64) << 16;
    let limit = ((((word >> 16) & 0xfff0) as u64) << 16) | 0xf_ffff;
    Window {
        physical_address: base,
        size_bytes: (limit + 1).saturating_sub(base),
    }
}

/// **The bus numbers word**: primary 0, secondary and subordinate [`SECONDARY_BUS`], keeping the
/// secondary latency timer the port reported.
/// Name: ratified 2026-12-16 (UTC).
#[must_use]
pub const fn bus_numbers(before: u32) -> u32 {
    (before & 0xff00_0000) | ((SECONDARY_BUS as u32) << 16) | ((SECONDARY_BUS as u32) << 8)
}

/// **What [`configure`] wrote and read back**: the port forwards bus [`SECONDARY_BUS`] and the
/// memory window.
/// Name: ratified 2026-12-16 (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forwarding {
    secondary_bus: u8,
    subordinate_bus: u8,
    memory_window: Window,
}

impl Forwarding {
    /// The secondary bus number as read back: the bus directly behind the port.
    /// Name: ratified 2026-12-16 (UTC).
    #[must_use]
    pub const fn secondary_bus(&self) -> u8 {
        self.secondary_bus
    }

    /// The subordinate bus number as read back: the highest bus behind the port.
    /// Name: ratified 2026-12-16 (UTC).
    #[must_use]
    pub const fn subordinate_bus(&self) -> u8 {
        self.subordinate_bus
    }

    /// The memory window as read back: the base and limit word decoded to a physical address and a
    /// size in bytes, at the 1 MiB granule the word counts in, the limit inclusive. A base above its
    /// limit forwards nothing and decodes to a size of 0.
    /// Name: ratified 2026-12-16 (UTC).
    #[must_use]
    pub const fn memory_window(&self) -> Window {
        self.memory_window
    }
}

/// Why [`configure`] refused, before it wrote anything.
/// Name: ratified 2026-12-16 (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigureError {
    /// `00:00.0` answered no vendor: configuration space is not decoding.
    /// Name: ratified 2026-12-16 (UTC).
    Absent,
    /// `00:00.0` is not a type 1 header, so it is not the root port this driver configures.
    /// Name: ratified 2026-12-16 (UTC).
    #[non_exhaustive]
    NotABridge {
        /// The header type, multifunction bit masked.
        /// Name: ratified 2026-12-16 (UTC).
        header_type: u8,
    },
    /// The memory window cannot be expressed in the 32-bit memory base and limit word.
    /// Name: ratified 2026-12-16 (UTC).
    #[non_exhaustive]
    WindowUnusable {
        /// Why [`memory_base_and_limit`] refused the window.
        /// Name: ratified 2026-12-16 (UTC).
        source: Error,
    },
}

impl core::fmt::Display for ConfigureError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Absent => formatter
                .write_str("root port answered no vendor: configuration space is not decoding"),
            Self::NotABridge { header_type } => {
                write!(
                    formatter,
                    "root port has header type {header_type}, not a bridge's type 1"
                )
            }
            Self::WindowUnusable { .. } => formatter
                .write_str("memory window cannot be expressed in the memory base and limit word"),
        }
    }
}

impl core::error::Error for ConfigureError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Absent | Self::NotABridge { .. } => None,
            Self::WindowUnusable { source } => Some(source),
        }
    }
}

/// **Configure the root port to forward bus [`SECONDARY_BUS`] and `memory`**, through `access`,
/// the caller's way into configuration space.
///
/// Writes the bus numbers, the memory window, closes the I/O window and the prefetchable window in
/// all 64 bits, and turns on memory decoding and bus mastering, so the base address registers the
/// kernel places behind it are reachable and the controller behind it can reach memory. Idempotent.
///
/// A refusal writes nothing: every check reads before the first write.
///
/// # Errors
///
/// [`ConfigureError::Absent`], [`ConfigureError::NotABridge`] and
/// [`ConfigureError::WindowUnusable`], checked in that order.
///
/// # Examples
///
/// ```
/// use jh7110_pci_express::root_port::ConfigureError;
/// use jh7110_pci_express::{PortNumber, root_port};
/// use pci_configuration_space::{BusDeviceFunction, ConfigurationAccess, Register};
/// struct RootPort(std::cell::RefCell<std::collections::HashMap<u32, u32>>);
/// impl ConfigurationAccess for RootPort {
///     fn read_u32(&self, _: BusDeviceFunction, register: Register<u32>) -> u32 {
///         self.0.borrow().get(&register.offset()).copied().unwrap_or(0)
///     }
///     fn write_u32(&self, _: BusDeviceFunction, register: Register<u32>, value: u32) {
///         self.0.borrow_mut().insert(register.offset(), value);
///     }
/// }
/// # fn main() -> Result<(), ConfigureError> {
/// let port = RootPort(std::cell::RefCell::new([(0x00, 0x0000_1556), (0x0c, 0x0001_0000)].into()));
/// let memory = PortNumber::One.mainline().memory_32_bit;
/// let forwarding = root_port::configure(&port, memory)?;
/// assert_eq!(forwarding.secondary_bus(), 1);
/// assert_eq!(forwarding.subordinate_bus(), 1);
/// assert_eq!(forwarding.memory_window(), memory);
/// # Ok(())
/// # }
/// ```
/// Name: ratified 2026-12-16 (UTC).
pub fn configure<A: ConfigurationAccess + ?Sized>(
    access: &A,
    memory: Window,
) -> Result<Forwarding, ConfigureError> {
    if access.read_u32(ROOT_PORT_LOCATION, VENDOR_ID_REGISTER) & 0xffff == 0xffff {
        return Err(ConfigureError::Absent);
    }
    let header_type = header_type(ROOT_PORT_LOCATION, access);
    if header_type != HEADER_TYPE_BRIDGE {
        return Err(ConfigureError::NotABridge { header_type });
    }
    let memory_word = match memory_base_and_limit(memory) {
        Ok(word) => word,
        Err(source) => return Err(ConfigureError::WindowUnusable { source }),
    };
    let before = access.read_u32(ROOT_PORT_LOCATION, BUS_NUMBERS_REGISTER);
    access.write_u32(
        ROOT_PORT_LOCATION,
        BUS_NUMBERS_REGISTER,
        bus_numbers(before),
    );
    access.write_u32(
        ROOT_PORT_LOCATION,
        MEMORY_BASE_AND_LIMIT_REGISTER,
        memory_word,
    );
    access.write_u32(ROOT_PORT_LOCATION, IO_BASE_AND_LIMIT_REGISTER, IO_CLOSED);
    access.write_u32(
        ROOT_PORT_LOCATION,
        PREFETCH_BASE_AND_LIMIT_REGISTER,
        PREFETCH_CLOSED,
    );
    access.write_u32(ROOT_PORT_LOCATION, PREFETCH_BASE_UPPER_32_BITS_REGISTER, 0);
    access.write_u32(ROOT_PORT_LOCATION, PREFETCH_LIMIT_UPPER_32_BITS_REGISTER, 0);
    let command = access.read_u32(ROOT_PORT_LOCATION, COMMAND_AND_STATUS_REGISTER) & 0xffff;
    access.write_u32(
        ROOT_PORT_LOCATION,
        COMMAND_AND_STATUS_REGISTER,
        command | u32::from(COMMAND_MEMORY_SPACE_ENABLE | COMMAND_BUS_MASTER_ENABLE),
    );
    let bus_word = access.read_u32(ROOT_PORT_LOCATION, BUS_NUMBERS_REGISTER);
    let memory_word_read_back = access.read_u32(ROOT_PORT_LOCATION, MEMORY_BASE_AND_LIMIT_REGISTER);
    Ok(Forwarding {
        secondary_bus: (bus_word >> 8) as u8,
        subordinate_bus: (bus_word >> 16) as u8,
        memory_window: memory_window(memory_word_read_back),
    })
}
