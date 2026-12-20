//! src/bme280.rs
//! BME280 sensor driver over I²C.

use crate::I2cBus;
use defmt::info;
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


    //.Read all 3 raw measurements, return (raw temp, pressure and humidity)
    pub async fn read_all(&mut self) {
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
        info!("raw: P={} T={} H={}", press_raw, temp_raw, hum_raw);

        // Kompensieren – Reihenfolge zwingend: T → P → H
        let (t_fine, t) = compensation::compensate_t(temp_raw, &self.cal);
        self.t_fine = t_fine;
        self.t = t;
        self.p = (compensation::compensate_p(press_raw, t_fine, &self.cal) >> 8) as u32; //_Q24.8 → Pa
        let h_q22_10: i64 = compensation::compensate_h(hum_raw, t_fine, &self.cal) as i64;
        self.c = (((h_q22_10 * 25) + 128) >> 8) as u32;         //_Q22.10 → 0,01 %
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

    //.Compensation for temperature. From self.t_fine and self.t, return in 0.01`C
    // fn compensate_t(&mut self, adc_t: i32) -> i32 {
    //     let var1 = (((adc_t >> 3) - ((self.dig_t1 as i32) << 1))
    //         .wrapping_mul(self.dig_t2 as i32)) >> 11;

    //     let t4 = (adc_t >> 4) - (self.dig_t1 as i32);
    //     let var2 = ((t4.wrapping_mul(t4)) >> 12)
    //         .wrapping_mul(self.dig_t3 as i32) >> 14;

    //     self.t_fine = var1 + var2;
    //     self.t_fine.wrapping_mul(5).wrapping_add(128) >> 8
    // }

    //.Compensation for pressure, need self.t_fine, return in Pa
    // fn compensate_p(&mut self, adc_p: i32) -> i64 {
    //     let mut var1 = (self.t_fine as i64) - 128_000;
    //     let mut var2 = var1 * var1 * (self.dig_p6 as i64);
    //     var2 = var2 + ((var1 * (self.dig_p5 as i64)) << 17);
    //     var2 = var2 + ((self.dig_p4 as i64) << 35);

    //     var1 = ((var1 * var1 * (self.dig_p3 as i64)) >> 8)
    //         + ((var1 * (self.dig_p2 as i64)) << 12);
    //     var1 = ((((1_i64) << 47) + var1) * (self.dig_p1 as i64)) >> 33;

    //     if var1 == 0 { self.p = 0; return 0; }

    //     let mut p = 1048576 - (adc_p as i64);
    //     p = (((p << 31) - var2) * 3125) / var1;
    //     var1 = ((self.dig_p9 as i64) * (p >> 13) * (p >> 13)) >> 25;
    //     var2 = ((self.dig_p8 as i64) * p) >> 19;
    //     ((p + var1 + var2) >> 8) + ((self.dig_p7 as i64) << 4)


    //     // //_Q24.8 -> 1 Pa
    //     // self.p = (p as u32) >> 8;
    //     // self.p
    // }

    //.Compensation for humidity, need self.t_fine, return in 0,01 %RH
    // fn compensate_h(&mut self, adc_h: i32) -> i32 {
    //     let mut v_x1 = self.t_fine - 76800;

    //     //_term 1
    //     let t1 = ((adc_h << 14)
    //         .wrapping_sub((self.dig_h4 as i32) << 20)
    //         .wrapping_sub((self.dig_h5 as i32).wrapping_mul(v_x1))
    //         .wrapping_add(16384)) >> 15;

    //     //_term 2
    //     let a = (v_x1.wrapping_mul(self.dig_h6 as i32)) >> 10;
    //     let b = ((v_x1.wrapping_mul(self.dig_h3 as i32)) >> 11).wrapping_add(32768);
    //     let c = (a.wrapping_mul(b)) >> 10;
    //     let d = c.wrapping_add(2097152);
    //     let e = d.wrapping_mul(self.dig_h2 as i32);
    //     let t2 = e.wrapping_add(8192) >> 14;

    //     v_x1 = t1.wrapping_mul(t2);

    //     //_correction
    //     let v15 = v_x1 >> 15;
    //     let corr = ((v15.wrapping_mul(v15)) >> 7)
    //         .wrapping_mul(self.dig_h1 as i32) >> 4;
    //     v_x1 = v_x1.wrapping_sub(corr);

    //     //_clamp of border
    //     v_x1 = v_x1.clamp(0, 419430300);

    //     v_x1 >> 12
    // }