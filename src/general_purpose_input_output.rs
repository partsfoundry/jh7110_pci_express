//! The system (SYS) general-purpose input and output (GPIO) controller's output words, four pins
//! to a word, one byte each, as OpenBSD's `sys/arch/riscv64/dev/stfpinctrl.c` (revision 1.4)
//! lays them out in `stfpinctrl_jh7110_config_pin` and `stfpinctrl_jh7110_set_pin`.

/// The first output-enable word.
#[doc(alias = "JH7110_DOEN")]
pub const OUTPUT_ENABLE_REGISTER: u32 = 0x000;
/// The output-enable field's width in a pin's byte.
pub const OUTPUT_ENABLE_MASK: u32 = 0x3f;
/// The output-enable value that drives the pin.
#[doc(alias = "JH7110_DOEN_ENABLE")]
pub const DRIVE: u32 = 0;
/// The first output word.
#[doc(alias = "JH7110_DOUT")]
pub const OUTPUT_REGISTER: u32 = 0x040;
/// The output field's width in a pin's byte.
pub const OUTPUT_MASK: u32 = 0x7f;
/// The output value for a low pin, the 0 `stfpinctrl_jh7110_set_pin` writes.
pub const LOW: u32 = 0;
/// The output value for a high pin, the 1 `stfpinctrl_jh7110_set_pin` writes.
pub const HIGH: u32 = 1;

/// How many pins the controller has: 64, as OpenBSD's `stfpinctrl.c` (revision 1.4) counts them in
/// `GPIO_NUM_PINS`.
#[doc(alias = "GPIO_NUM_PINS")]
pub const PINS: u32 = 64;

/// The word offset from a first word and the bit shift of `pin`'s byte. It takes a pin below
/// [`PINS`]; a larger pin lands in a word of another register.
#[must_use]
pub const fn word_and_shift(pin: u32) -> (u32, u32) {
    (4 * (pin / 4), 8 * (pin % 4))
}
