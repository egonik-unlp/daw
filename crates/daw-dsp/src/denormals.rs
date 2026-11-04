//! Flush-to-zero must be set the same way on every thread that renders, or a live render and an
//! export could differ on quiet tails.

/// Turns on flush-to-zero and denormals-are-zero for the calling thread. Allocates nothing and
/// makes no system call, so it is safe to call from the audio callback.
#[cfg(target_arch = "x86_64")]
pub fn enable_flush_to_zero() {
    const FLUSH_TO_ZERO: u32 = 1 << 15;
    const DENORMALS_ARE_ZERO: u32 = 1 << 6;
    let mut mxcsr: u32 = 0;
    // SAFETY: both instructions only touch the 4 bytes of `mxcsr`. Changing these two mode bits
    // affects only how very small floats round, and this crate is written to expect them set.
    unsafe {
        std::arch::asm!("stmxcsr [{}]", in(reg) &raw mut mxcsr, options(nostack));
        mxcsr |= FLUSH_TO_ZERO | DENORMALS_ARE_ZERO;
        std::arch::asm!("ldmxcsr [{}]", in(reg) &raw const mxcsr, options(nostack, readonly));
    }
}

#[cfg(not(target_arch = "x86_64"))]
pub fn enable_flush_to_zero() {}

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    use super::*;

    #[test]
    fn denormal_results_become_zero() {
        // A new thread, so the mode doesn't leak into other tests.
        std::thread::spawn(|| {
            let tiny = std::hint::black_box(f32::MIN_POSITIVE);
            assert!(std::hint::black_box(tiny / 4.0) > 0.0);
            enable_flush_to_zero();
            assert_eq!(std::hint::black_box(tiny / 4.0), 0.0);
        })
        .join()
        .unwrap();
    }
}
