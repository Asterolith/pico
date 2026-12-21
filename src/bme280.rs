//! src/bme280.rs
//! BME280 sensor driver over I²C.

use crate::I2cBus;
use embassy_rp::i2c;
use embassy_rp::peripherals::I2C0;

pub mod calibration;
pub mod compensation;
mod consts;

use calibration::CalibrationData;
use consts::*;

pub struct Bme280 {
    i2c: &'static I2cBus,
    address: u8,
    pub cal: CalibrationData,

    t_fine: i32,   // hochaufgelöste Temperatur (für P und H nötig)
    t: i32,        // 0,01 °C
    p: u32,        // 1 Pa
    c: u32,        // 0,01 %RH
}

impl Bme280 {
    //. Create a new BME280 instance with the given I2C bus and address
    pub async fn new(i2c: &'static I2cBus, address: u8) -> Self {
        Self { 
            i2c, address,
            cal: CalibrationData::zeroed(),
            t_fine: 0, t:0, p:0, c:0,
         }
    }

    // -- Check the chip ID of the BME280 sensor -- 
    pub async fn init(&mut self) {
        let id = self.read_u8(REG_CHIP_ID).await;
        if id != CHIP_ID_BME280 {
            panic!("BME280 not found, got: {:#04x}, expected ID: {:x}", id, CHIP_ID_BME280);
        }

        //_read compensation data
        self.cal = CalibrationData::read(self.i2c, self.address).await;
        self.configure().await;
        self.sanity_check().await;
        // info!("cal: t1={} p1={} h1={}", self.cal.dig_t1, self.cal.dig_p1, self.cal.dig_h1);
    }
    
    //. Read single byte from the given register address
    async fn read_u8(&mut self, reg: u8) -> u8 {
        let mut bus = self.i2c.lock().await;
        i2c_read_u8(&mut bus, self.address, reg).await
    }

    async fn write_u8(&mut self, reg: u8, value: u8) {
        let mut bus = self.i2c.lock().await;
        i2c_write_u8(&mut bus, self.address, reg, value).await;
    }

    async fn configure(&mut self) {
        //_1. Sensor in Sleep mode
        self.write_u8(REG_CTRL_MEAS, CTRL_MEAS_SLEEP).await;
        //_2. Humidity Oversampling ×1
        self.write_u8(REG_CTRL_HUM, CTRL_HUM_OSRS_1).await;
        //_3. 500 ms Standby, Filter aus, I²C
        self.write_u8(REG_CONFIG, CONFIG_500MS_NO_FILTER_I2C).await;
        //_4. Normal mode with  ×1 for temperature and pressure
        self.write_u8(REG_CTRL_MEAS, CTRL_MEAS_NORMAL).await;
    }

    //.Sanity check
    async fn sanity_check(&mut self) {
        if self.cal.dig_t1 < 1000 || self.cal.dig_p1 < 1000 || self.cal.dig_h1 == 0 {
            panic!("Calibration not loading: t1={} p1={} h1={}",
                    self.cal.dig_t1, self.cal.dig_p1, self.cal.dig_h1
                );
        }
    }

    //.Rejects the datasheet 'skipped measurement' markers and out-of-range values
    fn is_raw_plausible(temp_raw: i32, press_raw: i32, hum_raw: i32) -> bool {
        //_Datasheet skip markers (20-bit / 16-bit two's complement)
        const TEMP_SKIP:  i32 = -0x80000;   // -524288
        const PRESS_SKIP: i32 =  0x80000;   // +524288
        const HUM_SKIP:   i32 =  0x8000;    // +32768

        if temp_raw == TEMP_SKIP || press_raw == PRESS_SKIP || hum_raw == HUM_SKIP {
            return false;
        }

        // Conservative range checks (operating range with generous margin)
        // T: -40 °C .. +85 °C  →  adc_t typically 400_000 .. 700_000
        if !(200_000..=800_000).contains(&temp_raw)  { return false; }
        // P: 300 .. 1100 hPa    →  adc_p typically 300_000 .. 550_000
        if !(100_000..=700_000).contains(&press_raw) { return false; }
        // H: 0 .. 100 %RH       →  adc_h typically 5_000 .. 55_000
        if !(1_000..=65_000).contains(&hum_raw)      { return false; }

        true
    }

    //.Read all 3 raw measurements (raw temp, pressure and humidity)
    //.returns true if the reading was valid, false if rejected (last value kept)
    pub async fn read_all(&mut self) -> bool {
        let mut buf = [0_u8; 8];
        {   //.Burst read
            let mut i2c = self.i2c.lock().await;
            i2c.write_read_async(self.address, [REG_DATA_START], &mut buf)
                .await
                .expect("i2c read_all failed");
        }

        // buf[0..3] = press_msb, press_lsb, press_xlsb
        // buf[3..6] = temp_msb,  temp_lsb,  temp_xlsb
        // buf[6..8] = hum_msb,   hum_lsb
        
        //_Pressure: 20 bit, unsigned
        let press_raw = ((buf[0] as i32) << 12)
                        |   ((buf[1] as i32) << 4)
                        |   ((buf[2] as i32) >> 4);
        //_Temperatue: 20bit, sign extend
        let temp_u20 = ((buf[3] as u32) << 12)
                        |   ((buf[4] as u32) << 4)
                        |   ((buf[5] as u32) >> 4);
        let temp_raw = ((temp_u20 << 12) as i32) >> 12; //_sign extended
        //_Humidity: 16 bit, unsigned
        let hum_raw= ((buf[6] as i32) << 8) | (buf[7] as i32);

        //_Plausibility check
        if !Self::is_raw_plausible(temp_raw, press_raw, hum_raw) {
            return false;
        }

        //_Compensation, order must be followed: T → P → H
        let (t_fine, t) = compensation::compensate_t(temp_raw, &self.cal);
        self.t_fine = t_fine;
        self.t = t;
        self.p = (compensation::compensate_p(press_raw, t_fine, &self.cal) >> 8) as u32; //_Q24.8 → Pa
        let h_q22_10: i64 = compensation::compensate_h(hum_raw, t_fine, &self.cal) as i64;
        self.c = (((h_q22_10 * 25) + 128) >> 8) as u32;         //_Q22.10 → 0,01 %

        true
    }

    // ---- task 6: Getter ----
    pub fn get_temperature(&self) -> f64 { self.t as f64 / 100.0 }  // °C
    pub fn get_pressure(&self)    -> f64 { self.p as f64 / 100.0 }  // hPa
    pub fn get_humidity(&self)    -> f64 { self.c as f64 / 100.0 }  // %
}


// ----- Low-level I²C helpers (private to this module & descendants) -----
// Visible via `super::i2c_read_u8` etc. from `calibration.rs`.
async fn i2c_read_u8(bus: &mut i2c::I2c<'static, I2C0, i2c::Async>, addr: u8, reg: u8) -> u8 {
    let mut buf = [0u8];
    bus.write_read_async(addr, [reg], &mut buf).await.expect("I2C read_u8");
    buf[0]
}

async fn i2c_read_u16(bus: &mut i2c::I2c<'static, I2C0, i2c::Async>, addr: u8, reg: u8) -> u16 {
    let mut buf = [0u8; 2];
    bus.write_read_async(addr, [reg], &mut buf).await.expect("I2C read_u16");
    u16::from_le_bytes(buf)
}

async fn i2c_write_u8(bus: &mut i2c::I2c<'static, I2C0, i2c::Async>, addr: u8, reg: u8, val: u8) {
    bus.write_async(addr, [reg, val]).await.expect("I2C write_u8");
}
