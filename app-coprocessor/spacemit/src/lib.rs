#![no_std]
//! SpacemiT applications share the canonical startup/service implementation.
//! This package does not supply a deployed board contract or replace vendor PM.
#[cfg(feature = "board")]
pub use embassy_spacemit as hal;
pub use spacemit_firmware::{Echo, contract, io, trap};
pub use spacemit_ipc as ipc;
pub use spacemit_rpmi as rpmi;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Image {
    K1,
    K3Core1,
    K3Core0Experimental,
}
impl Image {
    pub const fn contract_image(self) -> u64 {
        match self {
            Self::K1 => 1,
            Self::K3Core1 => 2,
            Self::K3Core0Experimental => 3,
        }
    }
    pub const fn hart(self) -> u64 {
        if matches!(self, Self::K3Core1) { 1 } else { 0 }
    }
    pub const fn timer_hz(self) -> u32 {
        if matches!(self, Self::K1) {
            131072
        } else {
            24000000
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn absent_contract_never_authorizes_application_io() {
        for image in [Image::K1, Image::K3Core1, Image::K3Core0Experimental] {
            assert!(
                contract::Contract::ABSENT
                    .validate_physical(image.contract_image(), image.hart(), 0)
                    .is_err()
            );
        }
    }
    #[test]
    fn independent_image_selection_keeps_hart1_and_native_timer_rates() {
        assert_eq!(Image::K1.timer_hz(), 131072);
        assert_eq!(Image::K3Core1.hart(), 1);
        assert_eq!(Image::K3Core1.timer_hz(), 24000000);
        assert_eq!(Image::K3Core0Experimental.hart(), 0);
    }
}
