//! The words of one port's glue, relative to
//! [`crate::PortNumber::system_top_group_controller_offset_bytes`]. Each offset and field is NetBSD's
//! `sys/arch/riscv/starfive/jh7110_pcie.c` (revision 1.3), whose `STG_SYSCON_` spellings are the
//! aliases; OpenBSD's `stfpcie.c` (revision 1.4) gives the same offsets.

/// The `AXI` slave read-channel word; bits 20:17 select a physical function.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_AR_OFFSET")]
pub const READ_CHANNEL_REGISTER: u32 = 0x78;
/// [`READ_CHANNEL_REGISTER`]'s field the bring-up clears, bits 22:8.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_AXI4_SLVL_AR_MASK")]
pub const READ_CHANNEL_MASK: u32 = 0x7fff << 8;
/// [`READ_CHANNEL_REGISTER`]: the physical function select's shift.
/// Name: ratified 2026-12-16 (UTC).
pub const READ_CHANNEL_FUNCTION_SHIFT: u32 = 17;
/// The `AXI` slave write-channel word; bits 12:9 select a physical function.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_AW_OFFSET")]
pub const WRITE_CHANNEL_REGISTER: u32 = 0x7c;
/// [`WRITE_CHANNEL_REGISTER`]'s field the bring-up clears, bits 14:0.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_AXI4_SLVL_AW_MASK")]
pub const WRITE_CHANNEL_MASK: u32 = 0x7fff;
/// [`WRITE_CHANNEL_REGISTER`]: the physical function select's shift.
/// Name: ratified 2026-12-16 (UTC).
pub const WRITE_CHANNEL_FUNCTION_SHIFT: u32 = 9;
/// [`WRITE_CHANNEL_REGISTER`]: the controller asserts `CLKREQ#`.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_CLKREQ")]
pub const CLOCK_REQUEST: u32 = 1 << 22;
/// [`WRITE_CHANNEL_REGISTER`]: the reference clock source field, bits 19:18.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_CKREF_SRC_MASK")]
pub const REFERENCE_CLOCK_SOURCE_MASK: u32 = 0x3 << 18;
/// The reference clock source the bring-up selects, already shifted.
/// Name: ratified 2026-12-16 (UTC).
pub const REFERENCE_CLOCK_SOURCE: u32 = 2 << 18;
/// The root port word.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_RP_NEP_OFFSET")]
pub const ROOT_PORT_REGISTER: u32 = 0xe8;
/// [`ROOT_PORT_REGISTER`]: the port is a root port and not an endpoint.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_K_RP_NEP")]
pub const ROOT_PORT_NOT_ENDPOINT: u32 = 1 << 8;
/// The link status word.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_SYSCON_LNKSTA_OFFSET")]
pub const LINK_STATUS_REGISTER: u32 = 0x170;
/// [`LINK_STATUS_REGISTER`]: the data link layer is up. All three BSD drivers poll this bit.
/// The technical reference manual lists port 0's word (`STG SYSCON` offset `0x1b8`) only as
/// `u0_plda_pcie_test_out_pcie_127_96_`, a test output with no meaning given for each bit.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "STG_DATA_LINK_ACTIVE", alias = "STG_LINK_UP")]
pub const DATA_LINK_ACTIVE: u32 = 1 << 5;
/// The physical functions a port has; the bring-up disables every one but function 0.
/// Name: ratified 2026-12-16 (UTC).
#[doc(alias = "PCIE_FUNC_NUM")]
pub const FUNCTION_COUNT: u32 = 4;
