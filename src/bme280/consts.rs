//! Register addresses and configuration constants for the BME280.

// --- Chip identification ---
pub const REG_CHIP_ID:    u8 = 0xD0;
pub const CHIP_ID_BME280: u8 = 0x60;

// --- Control registers ---
pub const REG_CTRL_HUM:  u8 = 0xF2;
pub const REG_CTRL_MEAS: u8 = 0xF4;
pub const REG_CONFIG:    u8 = 0xF5;

// --- Data registers (burst start) ---
pub const REG_DATA_START: u8 = 0xF7;

// --- Configuration values ---
pub const CTRL_HUM_OSRS_1:             u8 = 0x01;
pub const CTRL_MEAS_SLEEP:             u8 = 0x24;
pub const CTRL_MEAS_NORMAL:            u8 = 0x27;
pub const CONFIG_500MS_NO_FILTER_I2C:  u8 = 0x80;

// --- Calibration register addresses ---
pub const REG_CALIB_T1: u8 = 0x88;
pub const REG_CALIB_T2: u8 = 0x8A;
pub const REG_CALIB_T3: u8 = 0x8C;

pub const REG_CALIB_P1: u8 = 0x8E;
pub const REG_CALIB_P2: u8 = 0x90;
pub const REG_CALIB_P3: u8 = 0x92;
pub const REG_CALIB_P4: u8 = 0x94;
pub const REG_CALIB_P5: u8 = 0x96;
pub const REG_CALIB_P6: u8 = 0x98;
pub const REG_CALIB_P7: u8 = 0x9A;
pub const REG_CALIB_P8: u8 = 0x9C;
pub const REG_CALIB_P9: u8 = 0x9E;

pub const REG_CALIB_H1: u8 = 0xA1;
pub const REG_CALIB_H2: u8 = 0xE1;
pub const REG_CALIB_H3: u8 = 0xE3;
pub const REG_CALIB_H4: u8 = 0xE4;
pub const REG_CALIB_H5: u8 = 0xE5;
pub const REG_CALIB_H6: u8 = 0xE6;
pub const REG_CALIB_H7: u8 = 0xE7;
