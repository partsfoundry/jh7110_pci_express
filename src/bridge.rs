//! **The `PLDA` `XpressRICH` bridge**: the registers in the controller's `apb` window, and the
//! address translation (ATR) table that maps the processor's windows onto PCI Express addresses.
//!
//! Every offset and bit agrees with the three BSD drivers for this controller, though not every
//! value written (the crate's header lists where they differ): OpenBSD's
//! `sys/arch/riscv64/dev/stfpcie.c` (revision 1.4), NetBSD's
//! `sys/arch/riscv/starfive/jh7110_pcie.c` (revision 1.3) and FreeBSD's
//! `sys/riscv/starfive/jh7110_pcie.c` (commit `c0771d8c78b4`). Where they leave a field's meaning
//! open, Microchip's `PolarFire` system-on-chip bare-metal library, which drives the same bridge,
//! settles it: `pf_pcie_regs.h` and `pf_pcie_types.h` at commit `3b8e2574ff56`. Each constant's
//! alias is the spelling one of those sources uses.

/// The general settings word. Bit 0 makes the controller a root port.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "GEN_SETTINGS")]
pub const GENERAL_SETTINGS_REGISTER: u32 = 0x80;
/// [`GENERAL_SETTINGS_REGISTER`]: the controller is a root port.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PORT_TYPE_RP")]
pub const ROOT_PORT_ENABLE: u32 = 1 << 0;

/// The root port's identification word: class in bits 31:8, revision in 7:0.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PCI_IDS_DW1")]
pub const ID_CLASS_AND_REVISION_REGISTER: u32 = 0x9c;
/// [`ID_CLASS_AND_REVISION_REGISTER`]: the revision field, which the bring-up keeps.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "REV_ID_MASK")]
pub const REVISION_MASK: u32 = 0xff;
/// The class and subclass a PCI-to-PCI bridge reports, `0x0604`, shifted to where
/// [`ID_CLASS_AND_REVISION_REGISTER`] holds it (programming interface 0).
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PCI_CLASS_BRIDGE_PCI")]
pub const CLASS_PCI_TO_PCI_BRIDGE: u32 = 0x0604 << 16;

/// The miscellaneous word.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PCIE_PCI_IOV_DW0")]
pub const MISCELLANEOUS_REGISTER: u32 = 0xb4;
/// [`MISCELLANEOUS_REGISTER`]: disable the physical function the `StarFive` glue currently selects.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PHY_FUNCTION_DIS")]
pub const PHYSICAL_FUNCTION_DISABLE: u32 = 1 << 15;

/// The window capabilities word.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PCIE_BAR_WIN")]
pub const WINDOW_CAPABILITIES_REGISTER: u32 = 0xfc;
/// [`WINDOW_CAPABILITIES_REGISTER`]: the prefetchable window takes 64-bit addresses.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PREF_MEM_WIN_64_SUPPORT")]
pub const PREFETCH_WINDOW_64_BIT: u32 = 1 << 3;

/// The message reception word.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PMSG_SUPPORT_RX")]
pub const MESSAGE_RECEPTION_REGISTER: u32 = 0x3f0;
/// [`MESSAGE_RECEPTION_REGISTER`]: forward latency tolerance reporting messages. The bring-up
/// clears it, as OpenBSD's, NetBSD's and FreeBSD's drivers do; none of them says why.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PMSG_LTR_SUPPORT")]
pub const LATENCY_TOLERANCE_REPORTING_RECEPTION: u32 = 1 << 2;

/// The local interrupt mask. A set bit lets the source interrupt the processor.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "IMASK_LOCAL")]
pub const LOCAL_INTERRUPT_MASK_REGISTER: u32 = 0x180;
/// The local interrupt status. Write a set bit to clear it.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ISTATUS_LOCAL")]
pub const LOCAL_INTERRUPT_STATUS_REGISTER: u32 = 0x184;
/// The address a device writes a message-signaled interrupt to, inside this window.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "IMSI_ADDR")]
pub const MESSAGE_SIGNALED_INTERRUPT_BUS_ADDRESS_REGISTER: u32 = 0x190;
/// The message-signaled interrupt status: one bit per vector, 32 vectors.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ISTATUS_MSI")]
pub const MESSAGE_SIGNALED_INTERRUPT_STATUS_REGISTER: u32 = 0x194;
/// [`LOCAL_INTERRUPT_STATUS_REGISTER`]: the four legacy interrupt lines, A to D, bits 24 to 27.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PM_MSI_INT_INTX")]
pub const LEGACY_INTERRUPTS_MASK: u32 = 0xf << 24;
/// [`LOCAL_INTERRUPT_STATUS_REGISTER`]: a message-signaled interrupt arrived.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PM_MSI_INT_MSI")]
pub const MESSAGE_SIGNALED_INTERRUPT: u32 = 1 << 28;

/// The root port's own type 1 configuration header, at this offset inside the bridge window.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "CONFIG_SPACE_ADDR_OFFSET")]
pub const ROOT_PORT_CONFIGURATION_OFFSET: u32 = 0x1000;
/// The root port's first base address register (BAR), BAR0, inside the bridge window. The
/// bring-up writes zero to it and to the word after it.
/// Name: ratified 2026-12-16 (UTC).
pub const ROOT_PORT_BASE_ADDRESS_REGISTER_0: u32 = ROOT_PORT_CONFIGURATION_OFFSET + 0x10;
/// The root port's BAR1, inside the bridge window.
/// Name: ratified 2026-12-16 (UTC).
pub const ROOT_PORT_BASE_ADDRESS_REGISTER_1: u32 = ROOT_PORT_CONFIGURATION_OFFSET + 0x14;

/// The first outbound translation entry: the processor's `AXI` slave 0 window 0.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR0_AXI4_SLV0_SRCADDR_PARAM")]
pub const OUTBOUND_SOURCE_LOW_REGISTER: u32 = 0x800;
/// The entry's source address, bits 63:32.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR0_AXI4_SLV0_SRC_ADDR")]
pub const OUTBOUND_SOURCE_HIGH_REGISTER: u32 = 0x804;
/// The entry's translated (PCI Express) address, bits 31:0.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR0_AXI4_SLV0_TRSL_ADDR_LSB")]
pub const OUTBOUND_TRANSLATION_LOW_REGISTER: u32 = 0x808;
/// The entry's translated address, bits 63:32.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR0_AXI4_SLV0_TRSL_ADDR_UDW")]
pub const OUTBOUND_TRANSLATION_HIGH_REGISTER: u32 = 0x80c;
/// The entry's interface: [`INTERFACE_TRANSMIT_RECEIVE`] or [`INTERFACE_CONFIGURATION`].
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR0_AXI4_SLV0_TRSL_PARAM")]
pub const OUTBOUND_INTERFACE_REGISTER: u32 = 0x810;
/// Bytes between one translation entry and the next.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR_ENTRY_SIZE")]
pub const TRANSLATION_ENTRY_BYTES: u32 = 32;
/// How many outbound entries the `AXI` slave 0 table holds.
/// Name: ratified 2026-12-16 (UTC).
pub const OUTBOUND_ENTRIES: u32 = 8;

/// [`OUTBOUND_SOURCE_LOW_REGISTER`]: the entry is in use.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR_IMPL")]
pub const TRANSLATION_ENABLE: u32 = 1 << 0;
/// [`OUTBOUND_SOURCE_LOW_REGISTER`]: the size field, bits 6:1, holding `log2(size) - 1`:
/// `PolarFire`'s `pf_pcie_types.h` gives a window of `2^(ATR_SIZE + 1)` bytes, and FreeBSD's
/// `jh7110_pcie_set_atr` writes `ilog2(size) - 1`.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PLDA_ATR_SIZE_MASK")]
pub const TRANSLATION_SIZE_EXPONENT_MASK: u32 = 0x3f << 1;
/// [`OUTBOUND_INTERFACE_REGISTER`]: memory reads and writes.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PCIE_TXRX_INTERFACE")]
pub const INTERFACE_TRANSMIT_RECEIVE: u32 = 0;
/// [`OUTBOUND_INTERFACE_REGISTER`]: configuration reads and writes, addressed as ECAM is.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PCIE_CONF_INTERFACE")]
pub const INTERFACE_CONFIGURATION: u32 = 1;

/// The first inbound translation entry's source word: PCI Express window 0, which maps what a
/// device addresses on the bus onto the processor's address space. Laid out as
/// [`OUTBOUND_SOURCE_LOW_REGISTER`] is.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR0_PCIE_WIN0_SRCADDR_PARAM")]
pub const INBOUND_SOURCE_LOW_REGISTER: u32 = 0x600;
/// The inbound entry's source address, bits 63:32.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "ATR0_PCIE_WIN0_SRC_ADDR")]
pub const INBOUND_SOURCE_HIGH_REGISTER: u32 = 0x604;
/// The size field the bring-up sets in [`INBOUND_SOURCE_LOW_REGISTER`], already shifted: `0x25`
/// (FreeBSD's `ATR0_PCIE_ATR_SIZE`, which its driver shifts as it writes), a window of 2^38
/// bytes (256 GiB) from bus address 0, so that a device's direct memory access reaches all of
/// memory. It is the field's value, so it replaces what [`TRANSLATION_SIZE_EXPONENT_MASK`] covers.
/// NetBSD's `jh7110_pcie_atr_init` and FreeBSD's `jh7110_pcie_set_atr` OR it into the word
/// instead; OpenBSD's driver leaves the entry as it finds it.
/// Name: ratified 2026-12-16 (UTC).
pub const INBOUND_SIZE_EXPONENT: u32 = 0x25 << 1;

/// The smallest window an entry translates: 4 KiB, the granule its source address keeps.
/// Name: ratified 2026-12-16 (UTC).
pub const MINIMUM_TRANSLATION_BYTES: u64 = 0x1000;

/// Why [`outbound_window`] refused a window.
/// Name: ratified 2026-12-16 (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The entry index is not below [`OUTBOUND_ENTRIES`].
    /// Name: ratified 2026-12-16 (UTC).
    EntryOutOfRange,
    /// The size is below [`MINIMUM_TRANSLATION_BYTES`].
    /// Name: ratified 2026-12-16 (UTC).
    SizeBelowMinimum,
    /// The size is not a power of two.
    /// Name: ratified 2026-12-16 (UTC).
    SizeNotPowerOfTwo,
    /// The processor address is not a multiple of the size.
    /// Name: ratified 2026-12-16 (UTC).
    PhysicalAddressNotAligned,
}

impl core::fmt::Display for Error {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::EntryOutOfRange => "translation entry index is past the outbound table",
            Self::SizeBelowMinimum => "window size is below the 4 KiB translation minimum",
            Self::SizeNotPowerOfTwo => "window size is not a power of two",
            Self::PhysicalAddressNotAligned => {
                "processor address is not aligned to the window size"
            }
        })
    }
}

impl core::error::Error for Error {}

/// **One outbound translation entry's five words**, as `(offset, value)` pairs in the order
/// FreeBSD's `jh7110_pcie_set_atr` writes them, for entry `index` mapping `size_bytes` of the
/// processor's address space at `processor_physical_address` onto `pci_bus_address`.
///
/// Entry 0 carries configuration requests and every other entry memory requests, as all three BSD
/// drivers assign them. Refuses an index past the table ([`Error::EntryOutOfRange`]), a size below
/// [`MINIMUM_TRANSLATION_BYTES`] ([`Error::SizeBelowMinimum`]) and a size that is not a power of
/// two ([`Error::SizeNotPowerOfTwo`]) and a processor address that is not a multiple of the size
/// ([`Error::PhysicalAddressNotAligned`]). The processor address must be aligned to the size,
/// so the low 12 bits the hardware reads as the size and enable fields are clear.
///
/// # Errors
///
/// [`Error::EntryOutOfRange`], [`Error::SizeBelowMinimum`], [`Error::SizeNotPowerOfTwo`] and
/// [`Error::PhysicalAddressNotAligned`], above, checked in that order.
/// Name: ratified 2026-12-16 (UTC).
pub const fn outbound_window(
    index: u32,
    processor_physical_address: u64,
    pci_bus_address: u64,
    size_bytes: u64,
) -> Result<[(u32, u32); 5], Error> {
    if index >= OUTBOUND_ENTRIES {
        return Err(Error::EntryOutOfRange);
    }
    if size_bytes < MINIMUM_TRANSLATION_BYTES {
        return Err(Error::SizeBelowMinimum);
    }
    if !size_bytes.is_power_of_two() {
        return Err(Error::SizeNotPowerOfTwo);
    }
    if processor_physical_address & (size_bytes - 1) != 0 {
        return Err(Error::PhysicalAddressNotAligned);
    }
    // At most 62, since `size_bytes` is a power of two of at least 4 KiB in a u64: always inside
    // the 6-bit field.
    let size_field = size_bytes.trailing_zeros() - 1;
    let base = index * TRANSLATION_ENTRY_BYTES;
    let interface = if index == 0 {
        INTERFACE_CONFIGURATION
    } else {
        INTERFACE_TRANSMIT_RECEIVE
    };
    // An address aligned to a size of at least 4 KiB has its low 12 bits clear, which the size and
    // enable fields use.
    let source_low = processor_physical_address as u32;
    Ok([
        (base + OUTBOUND_INTERFACE_REGISTER, interface),
        (
            base + OUTBOUND_SOURCE_LOW_REGISTER,
            source_low | ((size_field << 1) & TRANSLATION_SIZE_EXPONENT_MASK) | TRANSLATION_ENABLE,
        ),
        (
            base + OUTBOUND_SOURCE_HIGH_REGISTER,
            (processor_physical_address >> 32) as u32,
        ),
        (
            base + OUTBOUND_TRANSLATION_LOW_REGISTER,
            pci_bus_address as u32,
        ),
        (
            base + OUTBOUND_TRANSLATION_HIGH_REGISTER,
            (pci_bus_address >> 32) as u32,
        ),
    ])
}

/// **The window an entry's source word describes**: `Some(size_bytes)` when the entry is enabled
/// and its size field names a window a `u64` can count (field 63 would be 2^64 bytes).
/// The inverse of [`outbound_window`]'s size encoding, for a reader that checks what was
/// programmed.
/// Name: ratified 2026-12-16 (UTC).
#[must_use]
pub const fn translated_size_bytes(source_low: u32) -> Option<u64> {
    if source_low & TRANSLATION_ENABLE == 0 {
        return None;
    }
    let field = (source_low & TRANSLATION_SIZE_EXPONENT_MASK) >> 1;
    1u64.checked_shl(field + 1)
}
