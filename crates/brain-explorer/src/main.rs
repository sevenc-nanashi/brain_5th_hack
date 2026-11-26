#![no_std]
#![no_main]
extern crate alloc;

use brain_explorer::Explorer;
use brain_explorer::device::{Device, path};

mod usb;

#[reflex::main]
fn main() -> usb::StorageApp {
    usb::StorageApp::new(Explorer::new(Device))
}
