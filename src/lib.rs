//! src/lib.rs
#![no_std]

use embassy_rp::i2c;
use embassy_rp::peripherals::I2C0;
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::mutex::Mutex;
use defmt::info;

pub mod bme280;
pub mod light;
pub mod config;
pub mod test_compensation;

//. shared I²C bus type (async, thread-mode mutex).
//. Used by Bme280 and the bin.
pub type I2cBus = Mutex<NoopRawMutex, i2c::I2c<'static, I2C0, i2c::Async>>;