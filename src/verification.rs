//! Kani harnesses: the outbound window encoder and the root port's bus and window words, for every
//! input rather than the handful the tests name.

use crate::{Window, bridge, root_port};

/// Falsification: replayable `falsifications/verification.outbound_window_round_trips_its_size.patch`
/// Any accepted window encodes an enabled entry whose size field decodes back to the size, whose
/// source address is the processor address, aligned to the window's size, and whose words stay
/// inside the entry's 32 bytes.
#[kani::proof]
fn outbound_window_round_trips_its_size() {
    let index: u32 = kani::any();
    let processor_physical_address: u64 = kani::any();
    let pci_bus_address: u64 = kani::any();
    let size_bytes: u64 = kani::any();
    if let Ok(entry) = bridge::outbound_window(
        index,
        processor_physical_address,
        pci_bus_address,
        size_bytes,
    ) {
        assert!(index < bridge::OUTBOUND_ENTRIES);
        let base = index * bridge::TRANSLATION_ENTRY_BYTES;
        for (offset, _) in entry {
            assert!(offset >= base + bridge::OUTBOUND_SOURCE_LOW_REGISTER);
            assert!(
                offset
                    < base + bridge::OUTBOUND_SOURCE_LOW_REGISTER + bridge::TRANSLATION_ENTRY_BYTES
            );
        }
        let source = entry[1].1;
        assert_eq!(bridge::translated_size_bytes(source), Some(size_bytes));
        assert_eq!(
            source & 0xfff & !(bridge::TRANSLATION_SIZE_EXPONENT_MASK | 1),
            0
        );
        assert_eq!(processor_physical_address & (size_bytes - 1), 0);
        assert_eq!(source & !0xfff, processor_physical_address as u32);
        assert_eq!(entry[2].1, (processor_physical_address >> 32) as u32);
        assert_eq!(entry[0].1 == bridge::INTERFACE_CONFIGURATION, index == 0);
    }
}

/// Falsification: replayable `falsifications/verification.outbound_window_accepts_every_power_of_two_size.patch`
/// Every power of two from 4 KiB up is accepted at every index, at every address aligned to it.
#[kani::proof]
fn outbound_window_accepts_every_power_of_two_size() {
    let index: u32 = kani::any();
    let shift: u32 = kani::any();
    kani::assume(index < bridge::OUTBOUND_ENTRIES);
    kani::assume((12..64).contains(&shift));
    let physical_address = kani::any::<u64>() & !((1u64 << shift) - 1);
    assert!(bridge::outbound_window(index, physical_address, kani::any(), 1u64 << shift).is_ok());
}

/// Falsification: replayable `falsifications/verification.outbound_window_refuses_a_physical_address_not_aligned_to_its_size.patch`
/// An address that is not a multiple of the window's size is refused at every index.
#[kani::proof]
fn outbound_window_refuses_a_physical_address_not_aligned_to_its_size() {
    let index: u32 = kani::any();
    let shift: u32 = kani::any();
    let physical_address: u64 = kani::any();
    kani::assume(index < bridge::OUTBOUND_ENTRIES);
    kani::assume((12..64).contains(&shift));
    kani::assume(physical_address & ((1u64 << shift) - 1) != 0);
    assert_eq!(
        bridge::outbound_window(index, physical_address, kani::any(), 1u64 << shift),
        Err(bridge::Error::PhysicalAddressNotAligned)
    );
}

/// Falsification: replayable `falsifications/verification.bus_numbers_forward_bus_one_only.patch`
/// The bus numbers word always reads primary 0, secondary 1, subordinate 1, and keeps the latency
/// byte.
#[kani::proof]
fn bus_numbers_forward_bus_one_only() {
    let before: u32 = kani::any();
    let word = root_port::bus_numbers(before);
    assert_eq!(word & 0xff, 0);
    assert_eq!((word >> 8) & 0xff, u32::from(root_port::SECONDARY_BUS));
    assert_eq!((word >> 16) & 0xff, u32::from(root_port::SECONDARY_BUS));
    assert_eq!(word >> 24, before >> 24);
}

/// Falsification: replayable `falsifications/verification.memory_base_and_limit_forwards_exactly_the_window.patch`
/// An accepted memory window decodes, as a bridge reads the word, to exactly that window.
#[kani::proof]
fn memory_base_and_limit_forwards_exactly_the_window() {
    let window = Window {
        physical_address: kani::any(),
        size_bytes: kani::any(),
    };
    if let Ok(word) = root_port::memory_base_and_limit(window) {
        let base = u64::from(word & 0xfff0) << 16;
        let limit = (u64::from(word >> 16 & 0xfff0) << 16) | 0xf_ffff;
        assert_eq!(base, window.physical_address);
        assert_eq!(limit + 1, window.physical_address + window.size_bytes);
    }
}
