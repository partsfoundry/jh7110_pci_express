use std::cell::RefCell;

use pci_configuration_space::{
    BusDeviceFunction, ConfigurationAccess, Function, HEADER_TYPE_BRIDGE, Register, SegmentGroup,
    walk,
};

use crate::simulation::{Event, NON_VOLATILE_MEMORY_EXPRESS_CLASS, Simulated};
use crate::{
    Block, BringUpError, LINK_POLL_COUNT, LINK_POLL_INTERVAL_MILLISECONDS, PortNumber, Window,
    bridge, bring_up, glue, root_port,
};

fn walk_all(simulated: &Simulated) -> Vec<Function> {
    walk(simulated, SegmentGroup::ZERO, 0, 2).unwrap().collect()
}

fn configure(
    simulated: &Simulated,
    memory: Window,
) -> Result<root_port::Forwarding, root_port::ConfigureError> {
    root_port::configure(simulated, memory)
}

#[test]
fn configuration_window_encodes_as_the_drivers_program_it() {
    // 16 MiB at 0x9_4000_0000: log2 is 24, so the size field is 23 and the low word is
    // 0x4000_0000 | 23 << 1 | 1.
    let entry = bridge::outbound_window(0, 0x9_4000_0000, 0, 0x100_0000).unwrap();
    assert_eq!(
        entry,
        [
            (0x810, bridge::INTERFACE_CONFIGURATION),
            (0x800, 0x4000_002f),
            (0x804, 0x9),
            (0x808, 0),
            (0x80c, 0),
        ]
    );
    assert_eq!(bridge::translated_size_bytes(0x4000_002f), Some(0x100_0000));
}

#[test]
fn memory_window_uses_the_next_entry_and_the_memory_interface() {
    let entry = bridge::outbound_window(1, 0x3800_0000, 0x3800_0000, 0x800_0000).unwrap();
    assert_eq!(entry[0], (0x830, bridge::INTERFACE_TRANSMIT_RECEIVE));
    assert_eq!(entry[1], (0x820, 0x3800_0000 | (26 << 1) | 1));
    assert_eq!(entry[3], (0x828, 0x3800_0000));
}

#[test]
fn window_encoder_refuses_what_an_entry_cannot_hold() {
    assert_eq!(
        bridge::outbound_window(8, 0, 0, 0x1000),
        Err(bridge::Error::EntryOutOfRange)
    );
    assert!(bridge::outbound_window(7, 0, 0, 0x1000).is_ok());
    assert_eq!(
        bridge::outbound_window(0, 0, 0, 0x800),
        Err(bridge::Error::SizeBelowMinimum)
    );
    assert_eq!(
        bridge::outbound_window(0, 0, 0, 0),
        Err(bridge::Error::SizeBelowMinimum)
    );
    assert_eq!(
        bridge::outbound_window(0, 0, 0, 0x3000),
        Err(bridge::Error::SizeNotPowerOfTwo)
    );
}

#[test]
fn bring_up_trains_the_link_and_programs_three_windows() {
    let mut simulated = Simulated::new(PortNumber::One);
    let brought_up = bring_up(&mut simulated, &PortNumber::One.mainline()).unwrap();
    assert!(brought_up.is_link_up());
    assert_eq!(brought_up.link_poll_count(), 1);
    assert_eq!(brought_up.window_count(), 3);
    assert_eq!(
        brought_up.link_status() & glue::DATA_LINK_ACTIVE,
        glue::DATA_LINK_ACTIVE
    );
}

#[test]
fn bring_up_sets_the_glue_and_clocks_before_the_pins_and_windows() {
    let mut simulated = Simulated::new(PortNumber::One);
    let port = PortNumber::One.mainline();
    bring_up(&mut simulated, &port).unwrap();
    let base = PortNumber::One.system_top_group_controller_offset_bytes();
    let position = |wanted: &dyn Fn(&Event) -> bool| {
        simulated
            .events
            .iter()
            .position(wanted)
            .expect("event happened")
    };
    let root_port_glue = position(&|event| {
        matches!(event, Event::Write(Block::SystemTopGroupController, offset, _)
            if *offset == base + glue::ROOT_PORT_REGISTER)
    });
    let clocks = position(&|event| *event == Event::ClocksAndResets);
    let first_pin_word =
        position(&|event| matches!(event, Event::Write(Block::GeneralPurposeIo, _, _)));
    let root_port_enable = position(&|event| {
        matches!(
            event,
            Event::Write(Block::Bridge, bridge::GENERAL_SETTINGS_REGISTER, _)
        )
    });
    let configuration_entry = position(&|event| {
        matches!(
            event,
            Event::Write(Block::Bridge, bridge::OUTBOUND_SOURCE_LOW_REGISTER, _)
        )
    });
    assert!(root_port_glue < clocks);
    assert!(clocks < first_pin_word);
    assert!(first_pin_word < root_port_enable);
    assert!(root_port_enable < configuration_entry);
    let last_outbound_word = simulated
        .events
        .iter()
        .rposition(|event| {
            // The outbound table: eight entries of 0x20 bytes from 0x800.
            matches!(event, Event::Write(Block::Bridge, offset, _)
                if (bridge::OUTBOUND_SOURCE_LOW_REGISTER..bridge::OUTBOUND_SOURCE_LOW_REGISTER + 8 * 0x20)
                    .contains(offset))
        })
        .expect("an outbound entry was written");
    let inbound_size = position(&|event| {
        matches!(
            event,
            Event::Write(Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER, _)
        )
    });
    let inbound_high_word = position(&|event| {
        matches!(
            event,
            Event::Write(Block::Bridge, bridge::INBOUND_SOURCE_HIGH_REGISTER, _)
        )
    });
    assert!(configuration_entry < last_outbound_word);
    assert!(last_outbound_word < inbound_size);
    assert!(inbound_size < inbound_high_word);
    // Three functions disabled through the bridge's miscellaneous word.
    let disables = simulated
        .events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::Write(Block::Bridge, bridge::MISCELLANEOUS_REGISTER, _)
            )
        })
        .count();
    assert_eq!(disables, 3);
    // The function selects end cleared.
    assert_eq!(
        simulated.words[&(
            Block::SystemTopGroupController,
            base + glue::READ_CHANNEL_REGISTER
        )] & glue::READ_CHANNEL_MASK,
        0
    );
    let write_channel = simulated.words[&(
        Block::SystemTopGroupController,
        base + glue::WRITE_CHANNEL_REGISTER,
    )];
    assert_eq!(write_channel & glue::WRITE_CHANNEL_MASK, 0);
    assert_eq!(
        write_channel & (glue::CLOCK_REQUEST | glue::REFERENCE_CLOCK_SOURCE_MASK),
        glue::CLOCK_REQUEST | glue::REFERENCE_CLOCK_SOURCE
    );
    // Latency tolerance reporting is off, and the class reads as a bridge with the revision kept.
    assert_eq!(
        simulated.words[&(Block::Bridge, bridge::MESSAGE_RECEPTION_REGISTER)]
            & bridge::LATENCY_TOLERANCE_REPORTING_RECEPTION,
        0
    );
    assert_eq!(
        simulated.words[&(Block::Bridge, bridge::ID_CLASS_AND_REVISION_REGISTER)],
        bridge::CLASS_PCI_TO_PCI_BRIDGE | 2
    );
}

#[test]
fn port_zero_also_switches_its_physical_layer_out_of_usb_mode() {
    let mut simulated = Simulated::new(PortNumber::Zero);
    let brought_up = bring_up(&mut simulated, &PortNumber::Zero.mainline()).unwrap();
    assert!(brought_up.is_link_up());
    assert!(
        simulated
            .events
            .iter()
            .any(|event| matches!(event, Event::Write(Block::SystemController, _, _)))
    );
}

#[test]
fn port_one_writes_no_physical_layer_mode_bits() {
    let mut simulated = Simulated::new(PortNumber::One);
    bring_up(&mut simulated, &PortNumber::One.mainline()).unwrap();
    assert!(!simulated.events.iter().any(|event| matches!(
        event,
        Event::Write(Block::SystemController, _, _)
            | Event::Write(
                Block::SystemTopGroupController,
                crate::physical_layer::MODE_REGISTER,
                _
            )
    )));
}

#[test]
fn an_empty_slot_reports_link_down_after_every_poll_and_still_programs_windows() {
    let mut simulated = Simulated::new(PortNumber::One);
    simulated.device_fitted = false;
    let brought_up = bring_up(&mut simulated, &PortNumber::One.mainline()).unwrap();
    assert!(!brought_up.is_link_up());
    assert_eq!(brought_up.link_poll_count(), LINK_POLL_COUNT);
    assert_eq!(brought_up.window_count(), 3);
    // The root port still answers, and nothing is behind it.
    let found = walk_all(&simulated);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].header_type(), HEADER_TYPE_BRIDGE);
}

#[test]
fn a_stuck_reset_stops_before_the_fundamental_reset() {
    let mut simulated = Simulated::new(PortNumber::One);
    simulated.resets_stick = true;
    assert_eq!(
        bring_up(&mut simulated, &PortNumber::One.mainline()),
        Err(BringUpError::ClocksAndResetsNotReleased)
    );
    assert!(
        !simulated
            .events
            .iter()
            .any(|event| matches!(event, Event::Write(Block::GeneralPurposeIo, _, _)))
    );
}

#[test]
fn a_window_that_is_not_a_power_of_two_is_refused_by_index() {
    let mut simulated = Simulated::new(PortNumber::One);
    let mut port = PortNumber::One.mainline();
    port.memory_32_bit.size_bytes = 0x600_0000;
    assert_eq!(
        bring_up(&mut simulated, &port),
        Err(BringUpError::WindowNotExpressible {
            index: 1,
            source: bridge::Error::SizeNotPowerOfTwo
        })
    );
    assert!(simulated.events.is_empty());
}

#[test]
fn an_unaligned_prefetchable_window_is_refused_before_any_write() {
    let mut simulated = Simulated::new(PortNumber::One);
    let mut port = PortNumber::One.mainline();
    let window = port.prefetch_memory.as_mut().unwrap();
    window.physical_address += 0x1000;
    assert_eq!(
        bring_up(&mut simulated, &port),
        Err(BringUpError::WindowNotExpressible {
            index: 2,
            source: bridge::Error::PhysicalAddressNotAligned
        })
    );
    assert!(simulated.events.is_empty());
}

#[test]
fn a_bring_up_error_describes_only_its_own_level_and_hands_back_its_source() {
    use core::error::Error as _;
    let window = BringUpError::WindowNotExpressible {
        index: 1,
        source: bridge::Error::SizeNotPowerOfTwo,
    };
    assert_eq!(
        window.to_string(),
        "outbound translation entry 1 cannot hold its window"
    );
    assert_eq!(
        BringUpError::ResetPinOutOfRange { pin: 70 }.to_string(),
        "reset pin 70 is past the 64 pins of the system pin controller"
    );
    assert!(
        BringUpError::ResetPinOutOfRange { pin: 70 }
            .source()
            .is_none()
    );
    assert_eq!(
        BringUpError::ClocksAndResetsNotReleased.to_string(),
        "a reset of the port did not release"
    );
    assert_eq!(
        window.source().map(ToString::to_string).as_deref(),
        Some("window size is not a power of two")
    );
    assert!(BringUpError::ClocksAndResetsNotReleased.source().is_none());
}

#[test]
fn a_reset_pin_the_controller_does_not_have_is_refused_before_any_access() {
    for pin in [64, 70, u32::MAX] {
        let mut simulated = Simulated::new(PortNumber::One);
        let mut port = PortNumber::One.mainline();
        port.reset_pin = Some(pin);
        assert_eq!(
            bring_up(&mut simulated, &port),
            Err(BringUpError::ResetPinOutOfRange { pin })
        );
        assert!(simulated.events.is_empty());
    }
}

#[test]
fn the_last_reset_pin_the_controller_has_lands_in_the_top_byte() {
    let mut simulated = Simulated::new(PortNumber::One);
    for word in [0x3c, 0x7c] {
        simulated
            .words
            .insert((Block::GeneralPurposeIo, word), 0xffff_ffff);
    }
    let mut port = PortNumber::One.mainline();
    port.reset_pin = Some(63);
    bring_up(&mut simulated, &port).unwrap();
    let pin_writes: Vec<(u32, u32)> = simulated
        .events
        .iter()
        .filter_map(|event| match *event {
            Event::Write(Block::GeneralPurposeIo, offset, value) => Some((offset, value)),
            _ => None,
        })
        .collect();
    assert_eq!(
        pin_writes,
        [
            (0x7c, 0x80ff_ffff),
            (0x3c, 0xc0ff_ffff),
            (0x7c, 0x81ff_ffff),
            (0x3c, 0xc0ff_ffff),
        ]
    );
}

#[test]
fn nothing_answers_before_bring_up() {
    let simulated = Simulated::new(PortNumber::One);
    assert!(walk_all(&simulated).is_empty());
}

#[test]
fn the_non_volatile_memory_express_controller_is_hidden_until_the_root_port_forwards_bus_one() {
    let mut simulated = Simulated::new(PortNumber::One);
    let port = PortNumber::One.mainline();
    bring_up(&mut simulated, &port).unwrap();

    let before = walk_all(&simulated);
    assert_eq!(before.len(), 1, "only the root port, with zero bus numbers");
    assert_eq!(before[0].vendor_id(), 0x1556);

    let forwarding = configure(&simulated, port.memory_32_bit).unwrap();
    assert_eq!(forwarding.secondary_bus(), 1);
    assert_eq!(forwarding.subordinate_bus(), 1);
    assert_eq!(forwarding.memory_window(), port.memory_32_bit);

    let after = walk_all(&simulated);
    assert_eq!(after.len(), 2);
    assert_eq!(
        after[0].bus_device_function(),
        root_port::ROOT_PORT_LOCATION
    );
    let bridge = after[0].bridge().unwrap();
    assert_eq!(
        (bridge.primary(), bridge.secondary(), bridge.subordinate()),
        (0, 1, 1)
    );
    assert_eq!(
        after[1].bus_device_function(),
        BusDeviceFunction::new(1, 0, 0).unwrap()
    );
    assert_eq!(after[1].class_code(), NON_VOLATILE_MEMORY_EXPRESS_CLASS);
}

#[test]
fn the_non_volatile_memory_express_bar_sizes_through_the_configured_port() {
    let mut simulated = Simulated::new(PortNumber::One);
    let port = PortNumber::One.mainline();
    bring_up(&mut simulated, &port).unwrap();
    configure(&simulated, port.memory_32_bit).unwrap();
    let bar0 = BusDeviceFunction::new(1, 0, 0)
        .unwrap()
        .enhanced_configuration_access_mechanism_offset()
        + 0x10;
    simulated.configuration_write(bar0, 0xffff_ffff);
    let sized = simulated.configuration_read(bar0);
    assert_eq!(!(sized & !0xf) + 1, crate::simulation::ENDPOINT_BAR_BYTES);
}

#[test]
fn configure_refuses_an_absent_root_port() {
    let simulated = Simulated::new(PortNumber::One);
    let port = PortNumber::One.mainline();
    assert_eq!(
        configure(&simulated, port.memory_32_bit),
        Err(root_port::ConfigureError::Absent)
    );
}

#[test]
fn configure_refuses_a_window_the_word_cannot_express() {
    let mut simulated = Simulated::new(PortNumber::One);
    let port = PortNumber::One.mainline();
    bring_up(&mut simulated, &port).unwrap();
    let above_four_gibibytes = Window {
        physical_address: 0x9_8000_0000,
        size_bytes: 0x10_0000,
    };
    assert_eq!(
        configure(&simulated, above_four_gibibytes),
        Err(root_port::ConfigureError::WindowUnusable {
            source: root_port::Error::EndsAboveFourGibibytes
        })
    );
}

#[test]
fn memory_base_and_limit_counts_in_mebibytes() {
    let word = root_port::memory_base_and_limit(Window {
        physical_address: 0x3800_0000,
        size_bytes: 0x800_0000,
    });
    assert_eq!(word, Ok(0x3ff0_3800));
    assert_eq!(
        root_port::memory_base_and_limit(Window {
            physical_address: 0x3800_0000,
            size_bytes: 0,
        }),
        Err(root_port::Error::Empty)
    );
    assert_eq!(
        root_port::memory_base_and_limit(Window {
            physical_address: u64::MAX,
            size_bytes: 0x10_0000,
        }),
        Err(root_port::Error::EndsAboveFourGibibytes)
    );
    assert_eq!(
        root_port::memory_base_and_limit(Window {
            physical_address: 0xfff0_0000,
            size_bytes: 0x20_0000,
        }),
        Err(root_port::Error::EndsAboveFourGibibytes)
    );
    assert_eq!(
        root_port::memory_base_and_limit(Window {
            physical_address: 0x3800_8000,
            size_bytes: 0x10_0000,
        }),
        Err(root_port::Error::NotAligned)
    );
    assert_eq!(
        root_port::memory_base_and_limit(Window {
            physical_address: 0x3800_0000,
            size_bytes: 0x8_0000,
        }),
        Err(root_port::Error::NotAligned)
    );
}

#[test]
fn bus_numbers_keep_the_latency_timer() {
    assert_eq!(root_port::bus_numbers(0x4000_0000), 0x4001_0100);
    assert_eq!(root_port::bus_numbers(0xffff_ffff), 0xff01_0100);
}

#[test]
fn reset_pin_fields_land_in_their_byte() {
    use crate::general_purpose_io::word_and_shift;
    assert_eq!(word_and_shift(26), (24, 16));
    assert_eq!(word_and_shift(28), (28, 0));
}

#[test]
fn ports_map_from_their_domain() {
    assert_eq!(PortNumber::from_domain(0), Some(PortNumber::Zero));
    assert_eq!(PortNumber::from_domain(1), Some(PortNumber::One));
    assert_eq!(PortNumber::from_domain(2), None);
}

#[test]
fn register_fields_hold_the_values_their_sources_name() {
    // OpenBSD's, NetBSD's and FreeBSD's spellings at the cited revisions, and the manual's fields,
    // as numbers. The simulation reads these same constants, so only a literal here pins them.
    use crate::physical_layer;
    assert_eq!(bridge::ROOT_PORT_ENABLE, 0x1);
    assert_eq!(bridge::CLASS_PCI_TO_PCI_BRIDGE, 0x0604_0000);
    assert_eq!(bridge::PHYSICAL_FUNCTION_DISABLE, 0x8000);
    assert_eq!(bridge::PREFETCH_WINDOW_64_BIT, 0x8);
    assert_eq!(bridge::LATENCY_TOLERANCE_REPORTING_RECEPTION, 0x4);
    assert_eq!(bridge::LEGACY_INTERRUPTS_MASK, 0x0f00_0000);
    assert_eq!(bridge::MESSAGE_SIGNALED_INTERRUPT, 0x1000_0000);
    assert_eq!(bridge::ROOT_PORT_BASE_ADDRESS_REGISTER_0, 0x1010);
    assert_eq!(bridge::ROOT_PORT_BASE_ADDRESS_REGISTER_1, 0x1014);
    assert_eq!(bridge::TRANSLATION_ENABLE, 0x1);
    assert_eq!(glue::READ_CHANNEL_MASK, 0x007f_ff00);
    assert_eq!(glue::CLOCK_REQUEST, 0x0040_0000);
    assert_eq!(glue::REFERENCE_CLOCK_SOURCE, 0x0008_0000);
    assert_eq!(physical_layer::USB3_PHYSICAL_LAYER_ENABLE, 0x10);
    assert_eq!(physical_layer::MODE_MASK, 0x0030_0000);
    assert_eq!(physical_layer::USB3_BUS_WIDTH, 0x8);
    assert_eq!(physical_layer::USB_POWER_DOWN_RESET_SPLIT, 0x0002_0000);
    assert_eq!(bridge::INBOUND_SOURCE_LOW_REGISTER, 0x600);
    assert_eq!(bridge::INBOUND_SOURCE_HIGH_REGISTER, 0x604);
    assert_eq!(bridge::INBOUND_SIZE_EXPONENT, 0x25 << 1);
}

/// OpenBSD's and NetBSD's drivers read the link status 100 times, 1 millisecond apart: about 100
/// milliseconds in all. A budget of 10 reads 90 milliseconds apart waited 900.
#[test]
fn the_link_poll_budget_is_a_hundred_reads_a_millisecond_apart() {
    assert_eq!(LINK_POLL_COUNT, 100);
    assert_eq!(LINK_POLL_INTERVAL_MILLISECONDS, 1);
}

/// NetBSD's `jh7110_pcie_atr_init` and FreeBSD's `jh7110_pcie_set_atr` open inbound entry 0 over
/// 2^38 bytes from bus address 0, keeping the rest of the word.
#[test]
fn bring_up_opens_the_inbound_window_over_all_of_memory() {
    let mut simulated = Simulated::new(PortNumber::One);
    simulated
        .words
        .insert((Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER), 0x1);
    simulated.words.insert(
        (Block::Bridge, bridge::INBOUND_SOURCE_HIGH_REGISTER),
        0xdead,
    );
    bring_up(&mut simulated, &PortNumber::One.mainline()).unwrap();
    assert_eq!(
        simulated.words[&(Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER)],
        0x1 | (0x25 << 1)
    );
    assert_eq!(
        simulated.words[&(Block::Bridge, bridge::INBOUND_SOURCE_HIGH_REGISTER)],
        0
    );
    assert_eq!(
        bridge::translated_size_bytes(0x25 << 1 | bridge::TRANSLATION_ENABLE),
        Some(1 << 38)
    );
}

/// A cold VisionFive 2 holds `0x3b` in this word: enabled, size field `0x1d`. The size has to replace
/// that field. `OR`ed in, it reads `0x7b`, which is 2^62 bytes.
#[test]
fn bring_up_replaces_the_inbound_size_the_entry_already_holds() {
    let mut simulated = Simulated::new(PortNumber::One);
    simulated
        .words
        .insert((Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER), 0x3b);
    bring_up(&mut simulated, &PortNumber::One.mainline()).unwrap();
    let source = simulated.words[&(Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER)];
    assert_eq!(source, 0x4b);
    assert_eq!(bridge::translated_size_bytes(source), Some(1 << 38));
}

/// The entry's enable bit and source address stay as the entry holds them: only the size changes.
#[test]
fn bring_up_leaves_the_inbound_enable_bit_and_source_alone() {
    let mut simulated = Simulated::new(PortNumber::One);
    simulated.words.insert(
        (Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER),
        0xabcd_e03a,
    );
    bring_up(&mut simulated, &PortNumber::One.mainline()).unwrap();
    assert_eq!(
        simulated.words[&(Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER)],
        0xabcd_e04a
    );
}

/// The size field is set, never toggled: a board whose earlier firmware already opened the window
/// keeps it open through a second bring-up.
#[test]
fn bring_up_keeps_an_inbound_window_earlier_firmware_opened() {
    let open = (0x25 << 1) | bridge::TRANSLATION_ENABLE;
    let mut simulated = Simulated::new(PortNumber::One);
    simulated
        .words
        .insert((Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER), open);
    bring_up(&mut simulated, &PortNumber::One.mainline()).unwrap();
    assert_eq!(
        simulated.words[&(Block::Bridge, bridge::INBOUND_SOURCE_LOW_REGISTER)],
        open
    );
}

#[test]
fn each_port_has_its_own_glue_block_and_physical_layer() {
    assert_eq!(
        PortNumber::Zero.system_top_group_controller_offset_bytes(),
        0x48
    );
    assert_eq!(
        PortNumber::One.system_top_group_controller_offset_bytes(),
        0x1f8
    );
    assert_eq!(
        PortNumber::Zero.physical_layer_physical_address(),
        0x1021_0000
    );
    assert_eq!(
        PortNumber::One.physical_layer_physical_address(),
        0x1022_0000
    );
}

#[test]
fn window_encoder_takes_the_smallest_window() {
    let entry = bridge::outbound_window(2, 0x9_8000_1000, 0x9_8000_0000, 0x1000).unwrap();
    assert_eq!(
        entry,
        [
            (0x850, bridge::INTERFACE_TRANSMIT_RECEIVE),
            (0x840, 0x8000_1000 | (11 << 1) | 1),
            (0x844, 0x9),
            (0x848, 0x8000_0000),
            (0x84c, 0x9),
        ]
    );
}

#[test]
fn window_encoder_refuses_a_physical_address_not_aligned_to_the_window() {
    assert_eq!(
        bridge::outbound_window(2, 0x9_8000_0abc, 0x9_8000_0000, 0x1000),
        Err(bridge::Error::PhysicalAddressNotAligned)
    );
    assert_eq!(
        bridge::outbound_window(1, 0x3810_0000, 0x3810_0000, 0x800_0000),
        Err(bridge::Error::PhysicalAddressNotAligned)
    );
    assert!(bridge::outbound_window(1, 0x3800_0000, 0x3800_0000, 0x800_0000).is_ok());
}

#[test]
fn a_disabled_entry_translates_nothing() {
    assert_eq!(bridge::translated_size_bytes(0), None);
    assert_eq!(bridge::translated_size_bytes(0x4000_002e), None);
    assert_eq!(bridge::translated_size_bytes(0x1), Some(0x2));
}

#[test]
fn a_window_may_end_exactly_at_four_gibibytes() {
    assert_eq!(
        root_port::memory_base_and_limit(Window {
            physical_address: 0xfff0_0000,
            size_bytes: 0x10_0000,
        }),
        Ok(0xfff0_fff0)
    );
}

#[test]
fn every_refusal_has_its_own_message() {
    use bridge::Error as Bridge;
    use root_port::Error as RootPort;
    assert_eq!(
        Bridge::EntryOutOfRange.to_string(),
        "translation entry index is past the outbound table"
    );
    assert_eq!(
        Bridge::SizeBelowMinimum.to_string(),
        "window size is below the 4 KiB translation minimum"
    );
    assert_eq!(
        Bridge::SizeNotPowerOfTwo.to_string(),
        "window size is not a power of two"
    );
    assert_eq!(
        Bridge::PhysicalAddressNotAligned.to_string(),
        "processor address is not aligned to the window size"
    );
    assert_eq!(RootPort::Empty.to_string(), "memory window is empty");
    assert_eq!(
        RootPort::EndsAboveFourGibibytes.to_string(),
        "memory window ends above 4 GiB"
    );
    assert_eq!(
        RootPort::NotAligned.to_string(),
        "memory window is not aligned to the 1 MiB granule"
    );
    assert_eq!(
        root_port::ConfigureError::Absent.to_string(),
        "root port answered no vendor: configuration space is not decoding"
    );
    assert_eq!(
        root_port::ConfigureError::NotABridge { header_type: 0 }.to_string(),
        "root port has header type 0, not a bridge's type 1"
    );
    assert_eq!(
        root_port::ConfigureError::WindowUnusable {
            source: root_port::Error::NotAligned
        }
        .to_string(),
        "memory window cannot be expressed in the memory base and limit word"
    );
}

#[test]
fn configure_closes_the_prefetchable_window_in_all_64_bits() {
    let mut simulated = Simulated::new(PortNumber::One);
    let port = PortNumber::One.mainline();
    bring_up(&mut simulated, &port).unwrap();
    simulated.configuration_write(0x28, 1);
    simulated.configuration_write(0x2c, 0xffff_ffff);
    configure(&simulated, port.memory_32_bit).unwrap();
    let low = u64::from(simulated.configuration_read(0x24));
    let upper_base = u64::from(simulated.configuration_read(0x28));
    let upper_limit = u64::from(simulated.configuration_read(0x2c));
    assert_eq!((upper_base, upper_limit), (0, 0));
    let base = (upper_base << 32) | ((low & 0xfff0) << 16);
    let limit = (upper_limit << 32) | (low & 0xfff0_0000) | 0xf_ffff;
    assert!(base > limit);
}

#[test]
fn configure_keeps_the_command_bits_and_writes_no_status_bit() {
    use pci_configuration_space::{
        BUS_NUMBERS_REGISTER, COMMAND_REGISTER, ConfigurationAccess, Register,
    };

    /// A root port whose command word carries a status bit, recording every write.
    struct StatusBitSet(RefCell<Vec<(u32, u32)>>);

    impl ConfigurationAccess for StatusBitSet {
        fn read_u32(&self, _: BusDeviceFunction, register: Register<u32>) -> u32 {
            let offset = register.offset();
            match offset {
                0 => 0x0000_1556,
                // Header type 1 in bits 23:16 of the word at 0x0c.
                0x0c => 0x0001_0000,
                // A status bit set in the high half, which a write of one would clear.
                o if o == COMMAND_REGISTER.offset() => 0x0010_0004,
                o if o == BUS_NUMBERS_REGISTER.offset() => 0,
                _ => 0,
            }
        }

        fn write_u32(&self, _: BusDeviceFunction, register: Register<u32>, value: u32) {
            self.0.borrow_mut().push((register.offset(), value));
        }
    }

    let access = StatusBitSet(RefCell::new(Vec::new()));
    let configured = root_port::configure(
        &access,
        Window {
            physical_address: 0x3800_0000,
            size_bytes: 0x800_0000,
        },
    );
    let writes = access.0.into_inner();
    assert!(configured.is_ok());
    assert_eq!(
        writes.last(),
        Some(&(COMMAND_REGISTER.offset(), 0x0000_0006))
    );
}

#[test]
fn port_one_selects_each_function_in_its_own_glue_block() {
    let mut simulated = Simulated::new(PortNumber::One);
    bring_up(&mut simulated, &PortNumber::One.mainline()).unwrap();
    // 0x1f8 + 0x78 and 0x1f8 + 0x7c: the read and write channel words of port 1's glue.
    let channel_writes: Vec<(u32, u32)> = simulated
        .events
        .iter()
        .filter_map(|event| match *event {
            Event::Write(Block::SystemTopGroupController, offset @ (0x270 | 0x274), value) => {
                Some((offset, value))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        channel_writes,
        [
            (0x274, 0x0008_0000),
            (0x274, 0x0048_0000),
            (0x270, 0x0002_0000),
            (0x274, 0x0048_0200),
            (0x270, 0x0004_0000),
            (0x274, 0x0048_0400),
            (0x270, 0x0006_0000),
            (0x274, 0x0048_0600),
            (0x270, 0),
            (0x274, 0x0048_0000),
        ]
    );
}

#[test]
fn port_zero_drives_its_reset_pin_in_the_byte_its_pin_selects() {
    // Port 0's PERST# is pin 26: the word at 24, bits 23:16. Every other bit starts set, and the
    // bring-up must leave each one as it found it.
    let mut simulated = Simulated::new(PortNumber::Zero);
    for word in [0x18, 0x58] {
        simulated
            .words
            .insert((Block::GeneralPurposeIo, word), 0xffff_ffff);
    }
    let _ = bring_up(&mut simulated, &PortNumber::Zero.mainline());
    let pin_writes: Vec<(u32, u32)> = simulated
        .events
        .iter()
        .filter_map(|event| match *event {
            Event::Write(Block::GeneralPurposeIo, offset, value) => Some((offset, value)),
            _ => None,
        })
        .collect();
    assert_eq!(
        pin_writes,
        [
            (0x58, 0xff80_ffff),
            (0x18, 0xffc0_ffff),
            (0x58, 0xff81_ffff),
            (0x18, 0xffc0_ffff),
        ]
    );
}

/// A root port that answers `vendor` at 0x00, `header` at 0x0c and `memory_base_and_limit` at
/// 0x20, and records every write.
struct RecordingPort {
    vendor: u32,
    header: u32,
    memory_base_and_limit: u32,
    bus_numbers: u32,
    writes: RefCell<Vec<(u32, u32)>>,
}

impl RecordingPort {
    fn new(vendor: u32, header: u32) -> Self {
        Self {
            vendor,
            header,
            memory_base_and_limit: 0,
            bus_numbers: 0,
            writes: RefCell::new(Vec::new()),
        }
    }
}

impl ConfigurationAccess for RecordingPort {
    fn read_u32(&self, _: BusDeviceFunction, register: Register<u32>) -> u32 {
        match register.offset() {
            0 => self.vendor,
            0x0c => self.header,
            0x18 => self.bus_numbers,
            0x20 => self.memory_base_and_limit,
            _ => 0,
        }
    }

    fn write_u32(&self, _: BusDeviceFunction, register: Register<u32>, value: u32) {
        self.writes.borrow_mut().push((register.offset(), value));
    }
}

#[test]
fn configure_writes_nothing_when_it_refuses() {
    let mainline = PortNumber::One.mainline().memory_32_bit;

    let absent = RecordingPort::new(0xffff_ffff, 0x0001_0000);
    assert_eq!(
        root_port::configure(&absent, mainline),
        Err(root_port::ConfigureError::Absent)
    );
    assert!(absent.writes.borrow().is_empty());

    let endpoint = RecordingPort::new(0x0000_1556, 0x0000_0000);
    assert_eq!(
        root_port::configure(&endpoint, mainline),
        Err(root_port::ConfigureError::NotABridge { header_type: 0 })
    );
    assert!(endpoint.writes.borrow().is_empty());

    let above = RecordingPort::new(0x0000_1556, 0x0001_0000);
    let above_four_gibibytes = Window {
        physical_address: 0x9_8000_0000,
        size_bytes: 0x10_0000,
    };
    assert_eq!(
        root_port::configure(&above, above_four_gibibytes),
        Err(root_port::ConfigureError::WindowUnusable {
            source: root_port::Error::EndsAboveFourGibibytes
        })
    );
    assert!(above.writes.borrow().is_empty());

    // Positive control: the double does see a write when the port is configured.
    let good = RecordingPort::new(0x0000_1556, 0x0001_0000);
    assert!(root_port::configure(&good, mainline).is_ok());
    assert!(!good.writes.borrow().is_empty());
}

#[test]
fn configure_refusal_passes_through_question_mark() {
    fn forward(access: &RecordingPort, memory: Window) -> Result<u8, root_port::ConfigureError> {
        Ok(root_port::configure(access, memory)?.secondary_bus())
    }

    let absent = RecordingPort::new(0xffff_ffff, 0x0001_0000);
    assert_eq!(
        forward(&absent, PortNumber::One.mainline().memory_32_bit),
        Err(root_port::ConfigureError::Absent)
    );
}

#[test]
fn forwarding_reports_the_bus_numbers_read_back() {
    let mut port = RecordingPort::new(0x0000_1556, 0x0001_0000);
    // Primary 0, secondary 0x05, subordinate 0x1f: bits 15:8 and 23:16 of the bus numbers word.
    port.bus_numbers = 0x001f_0500;
    let forwarding = root_port::configure(&port, PortNumber::One.mainline().memory_32_bit).unwrap();
    assert_eq!(forwarding.secondary_bus(), 0x05);
    assert_eq!(forwarding.subordinate_bus(), 0x1f);
}

#[test]
fn forwarding_decodes_a_closed_window_to_size_zero() {
    let mut port = RecordingPort::new(0x0000_1556, 0x0001_0000);
    // The base is above the limit, so the port forwards nothing.
    port.memory_base_and_limit = 0x0000_fff0;
    let forwarding = root_port::configure(&port, PortNumber::One.mainline().memory_32_bit).unwrap();
    assert_eq!(forwarding.memory_window().size_bytes, 0);
    assert_eq!(forwarding.memory_window().physical_address, 0xfff0_0000);
}

#[test]
fn memory_window_inverts_memory_base_and_limit() {
    for window in [
        PortNumber::Zero.mainline().memory_32_bit,
        PortNumber::One.mainline().memory_32_bit,
        Window {
            physical_address: 0,
            size_bytes: 0x10_0000,
        },
        Window {
            physical_address: 0xfff0_0000,
            size_bytes: 0x10_0000,
        },
    ] {
        let word = root_port::memory_base_and_limit(window).unwrap();
        assert_eq!(root_port::memory_window(word), window);
    }
}

#[test]
fn configure_window_refusal_names_its_source() {
    use core::error::Error as _;

    let refusal = root_port::ConfigureError::WindowUnusable {
        source: root_port::Error::Empty,
    };
    assert_eq!(
        refusal.source().map(ToString::to_string).as_deref(),
        Some("memory window is empty")
    );
    assert!(root_port::ConfigureError::Absent.source().is_none());
    assert!(
        root_port::ConfigureError::NotABridge { header_type: 0 }
            .source()
            .is_none()
    );
}
