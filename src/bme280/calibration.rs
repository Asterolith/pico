//! Factory-programmed calibration coefficients (18 values).

use crate::I2cBus;
use super::consts::*;
use super::{i2c_read_u8, i2c_read_u16};

//.All 18 compensation coefficients read from the BME280's NVM.
#[derive(Copy, Clone)]
pub struct CalibrationData {
    pub dig_t1: u16, pub dig_t2: i16, pub dig_t3: i16,

    pub dig_p1: u16, pub dig_p2: i16, pub dig_p3: i16,
    pub dig_p4: i16, pub dig_p5: i16, pub dig_p6: i16,
    pub dig_p7: i16, pub dig_p8: i16, pub dig_p9: i16,

    pub dig_h1: u8,  pub dig_h2: i16, pub dig_h3: u8,
    pub dig_h4: i16, pub dig_h5: i16, pub dig_h6: i8,
}

impl CalibrationData {
    pub const fn zeroed() -> Self {
        Self {
            dig_t1: 0, dig_t2: 0, dig_t3: 0,
            dig_p1: 0, dig_p2: 0, dig_p3: 0, dig_p4: 0,
            dig_p5: 0, dig_p6: 0, dig_p7: 0, dig_p8: 0, dig_p9: 0,
            dig_h1: 0, dig_h2: 0, dig_h3: 0,
            dig_h4: 0, dig_h5: 0, dig_h6: 0,
        }
    }

    //_Reads all 18 coefficients. Locks the I²C bus once for the whole read.
    pub async fn read(i2c: &'static I2cBus, address: u8) -> Self {
        let mut bus = i2c.lock().await;
        let mut c = Self::zeroed();

        // Temperature
        c.dig_t1 = i2c_read_u16(&mut bus, address, REG_CALIB_T1).await;
        c.dig_t2 = i2c_read_u16(&mut bus, address, REG_CALIB_T2).await as i16;
        c.dig_t3 = i2c_read_u16(&mut bus, address, REG_CALIB_T3).await as i16;

        // Pressure
        c.dig_p1 = i2c_read_u16(&mut bus, address, REG_CALIB_P1).await;
        c.dig_p2 = i2c_read_u16(&mut bus, address, REG_CALIB_P2).await as i16;
        c.dig_p3 = i2c_read_u16(&mut bus, address, REG_CALIB_P3).await as i16;
        c.dig_p4 = i2c_read_u16(&mut bus, address, REG_CALIB_P4).await as i16;
        c.dig_p5 = i2c_read_u16(&mut bus, address, REG_CALIB_P5).await as i16;
        c.dig_p6 = i2c_read_u16(&mut bus, address, REG_CALIB_P6).await as i16;
        c.dig_p7 = i2c_read_u16(&mut bus, address, REG_CALIB_P7).await as i16;
        c.dig_p8 = i2c_read_u16(&mut bus, address, REG_CALIB_P8).await as i16;
        c.dig_p9 = i2c_read_u16(&mut bus, address, REG_CALIB_P9).await as i16;

        // Humidity
        c.dig_h1 = i2c_read_u8(&mut bus, address, REG_CALIB_H1).await;
        c.dig_h2 = i2c_read_u16(&mut bus, address, REG_CALIB_H2).await as i16;
        c.dig_h3 = i2c_read_u8(&mut bus, address, REG_CALIB_H3).await;

        let e4 = i2c_read_u8(&mut bus, address, REG_CALIB_H4).await;
        let e5 = i2c_read_u8(&mut bus, address, REG_CALIB_H5).await;
        let e6 = i2c_read_u8(&mut bus, address, REG_CALIB_H6).await;
        c.dig_h4 = ((e4 as i16) << 4) | ((e5 & 0x0F) as i16);
        c.dig_h5 = ((e6 as i16) << 4) | (((e5 & 0xF0) >> 4) as i16);

        c.dig_h6 = i2c_read_u8(&mut bus, address, REG_CALIB_H7).await as i8;

        c
    }
}