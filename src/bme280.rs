//! src/bme280.rs
//! This module provides an interface to the BME280 sensor over I2C.

use crate::I2cBus;
use crate::info;

const REG_CHIP_ID: u8 = 0xD0; //. Adress of the Chip-ID-Register for the BME280
const CHIP_ID_BME280: u8 = 0x60; //. Expected value of the Chip-ID-Register for the BME280

const REG_CTRL_HUM: u8 = 0xF2;
const REG_CTRL_MEAS: u8 = 0xF4;
const REG_CONFIG: u8 = 0xF5;
const REG_DATA_START: u8 = 0xF7;

const CTRL_HUM_OSRS_1: u8 = 0x01;
const CTRL_MEAS_SLEEP: u8 = 0x24;
const CTRL_MEAS_NORMAL: u8 = 0x27;
const CONFIG_500MS_NO_FILTER_I2C: u8 = 0x80;

pub struct Bme280 {
    i2c: &'static I2cBus,
    address: u8,

    //_Temperature compensation parameter
    dig_t1: u16,    dig_t2: i16,    dig_t3: i16,

    //_Pressure compensation
    dig_p1: u16,    dig_p2: i16,    dig_p3: i16,
    dig_p4: i16,    dig_p5: i16,    dig_p6: i16,
    dig_p7: i16,    dig_p8: i16,    dig_p9: i16,
    //_humidity compenstion
    dig_h1: u8,     dig_h2: i16,    dig_h3: u8,
    dig_h4: i16,    dig_h5: i16,    dig_h6: i8,

    t_fine: i32,   // hochaufgelöste Temperatur (für P und H nötig)
    t: i32,        // Temperatur in 0,01 °C
    p: u32,        // Luftdruck in 1 Pa
    c: u32,        // Luftfeuchtigkeit in 0,01 %RH
}

impl Bme280 {
    //. Create a new BME280 instance with the given I2C bus and address
    pub async fn new(i2c: &'static I2cBus, address: u8) -> Self {
        Self { 
            i2c, address,
            dig_t1: 0, dig_t2: 0, dig_t3: 0,
            dig_p1: 0, dig_p2: 0, dig_p3: 0, dig_p4: 0,
            dig_p5: 0, dig_p6: 0, dig_p7: 0, dig_p8: 0, dig_p9: 0,
            dig_h1: 0, dig_h2: 0, dig_h3: 0,
            dig_h4: 0, dig_h5: 0, dig_h6: 0,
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
        self.read_compensation_data().await;

        self.configure().await;
    }

    
    //. Read single byte from the given register address
    async fn read_u8(&mut self, reg: u8) -> u8 {
        let mut buf = [0_u8];
        let mut i2c = self.i2c.lock().await;
        i2c.write_read_async(self.address, [reg], &mut buf)
            .await
            .expect("I2c read failed u8");
        buf[0]
    }

    //. Method to read 2x 8bit and convert them to u16
    async fn read_u16(&mut self, reg: u8) -> u16 {
        let mut buf = [0_u8; 2];
        let mut i2c = self.i2c.lock().await;
        i2c.write_read_async(self.address, [reg], &mut buf)
            .await
            .expect("I2c failed to read u16");
        u16::from_le_bytes(buf)
    }

    async fn read_compensation_data(&mut self) {
        // --- Temperatur (0x88 ... 0x8D) ---
        self.dig_t1 = self.read_u16(0x88).await;
        self.dig_t2 = self.read_u16(0x8A).await as i16;
        self.dig_t3 = self.read_u16(0x8C).await as i16;

        // --- Pressure (0x8E ... 0x9F) ---
        self.dig_p1 = self.read_u16(0x8E).await;
        self.dig_p2 = self.read_u16(0x90).await as i16;
        self.dig_p3 = self.read_u16(0x92).await as i16;
        self.dig_p4 = self.read_u16(0x94).await as i16;
        self.dig_p5 = self.read_u16(0x96).await as i16;
        self.dig_p6 = self.read_u16(0x98).await as i16;
        self.dig_p7 = self.read_u16(0x9A).await as i16;
        self.dig_p8 = self.read_u16(0x9C).await as i16;
        self.dig_p9 = self.read_u16(0x9E).await as i16;

        // --- Humidity ---
        self.dig_h1 = self.read_u8(0xA1).await;

        self.dig_h2 = self.read_u16(0xE1).await as i16;
        self.dig_h3 = self.read_u8(0xE3).await;

        let e4 = self.read_u8(0xE4).await;
        let e5 = self.read_u8(0xE5).await;
        let e6 = self.read_u8(0xE6).await;
        self.dig_h4 = ((e4 as i16) << 4) | ((e5 & 0x0F) as i16);
        self.dig_h5 = ((e6 as i16) << 4) | ((e5 & 0xF0) >> 4) as i16;

        self.dig_h6 = self.read_u8(0xE7).await as i8;
    }


    async fn write_u8(&mut self, reg: u8, value: u8) {
        let mut i2c = self.i2c.lock().await;
        i2c.write_async(self.address, [reg, value])
            .await
            .expect("I2C write failed");
    }

    async fn configure(&mut self) {
        // 1. Sensor in Sleep mode setzen
        self.write_u8(REG_CTRL_MEAS, CTRL_MEAS_SLEEP).await;
        // 2. Feuchtigkeits-Oversampling ×1
        self.write_u8(REG_CTRL_HUM, CTRL_HUM_OSRS_1).await;
        // 3. 500 ms Standby, Filter aus, I²C
        self.write_u8(REG_CONFIG, CONFIG_500MS_NO_FILTER_I2C).await;
        // 4. Normal mode mit ×1 für Temperatur und Druck
        self.write_u8(REG_CTRL_MEAS, CTRL_MEAS_NORMAL).await;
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

        //_Himidity: 16 bit, unsigned
        let hum_raw= ((buf[6] as i32) << 8) | (buf[7] as i32);

         // Kompensieren – Reihenfolge zwingend: T → P → H
        self.t = self.compensate_t(temp_raw);
        self.p = (self.compensate_p(press_raw) >> 8) as u32;     // Q24.8 → Pa
        let h_q22_10: i64 = self.compensate_h(hum_raw) as i64;
        self.c = (((h_q22_10 * 25) + 128) >> 8) as u32;          // Q22.10 → 0,01 %
    }
    
    //.Compensation for temperature. From self.t_fine and self.t, return in 0.01`C
    fn compensate_t(&mut self, adc_t: i32) -> i32 {
        let var1 = (((adc_t >> 3) - ((self.dig_t1 as i32) << 1))
            .wrapping_mul(self.dig_t2 as i32)) >> 11;

        let t4 = (adc_t >> 4) - (self.dig_t1 as i32);
        let var2 = ((t4.wrapping_mul(t4)) >> 12)
            .wrapping_mul(self.dig_t3 as i32) >> 14;

        self.t_fine = var1 + var2;
        self.t_fine.wrapping_mul(5).wrapping_add(128) >> 8
    }

    //.Compensation for pressure, need self.t_fine, return in Pa
    fn compensate_p(&mut self, adc_p: i32) -> i64 {
        let mut var1 = (self.t_fine as i64) - 128_000;
        let mut var2 = var1 * var1 * (self.dig_p6 as i64);
        var2 = var2 + ((var1 * (self.dig_p5 as i64)) << 17);
        var2 = var2 + ((self.dig_p4 as i64) << 35);

        var1 = ((var1 * var1 * (self.dig_p3 as i64)) >> 8)
            + ((var1 * (self.dig_p2 as i64)) << 12);
        var1 = ((((1_i64) << 47) + var1) * (self.dig_p1 as i64)) >> 33;

        if var1 == 0 { self.p = 0; return 0; }

        let mut p = 1048576 - (adc_p as i64);
        p = (((p << 31) - var2) * 3125) / var1;
        var1 = ((self.dig_p9 as i64) * (p >> 13) * (p >> 13)) >> 25;
        var2 = ((self.dig_p8 as i64) * p) >> 19;
        ((p + var1 + var2) >> 8) + ((self.dig_p7 as i64) << 4)


        // //_Q24.8 -> 1 Pa
        // self.p = (p as u32) >> 8;
        // self.p
    }

    //.Compensation for humidity, need self.t_fine, return in 0,01 %RH
    fn compensate_h(&mut self, adc_h: i32) -> i32 {
        let mut v_x1 = self.t_fine - 76800;

        //_term 1
        let t1 = ((adc_h << 14)
            .wrapping_sub((self.dig_h4 as i32) << 20)
            .wrapping_sub((self.dig_h5 as i32).wrapping_mul(v_x1))
            .wrapping_add(16384)) >> 15;

        //_term 2
        let a = (v_x1.wrapping_mul(self.dig_h6 as i32)) >> 10;
        let b = ((v_x1.wrapping_mul(self.dig_h3 as i32)) >> 11).wrapping_add(32768);
        let c = (a.wrapping_mul(b)) >> 10;
        let d = c.wrapping_add(2097152);
        let e = d.wrapping_mul(self.dig_h2 as i32);
        let t2 = e.wrapping_add(8192) >> 14;

        v_x1 = t1.wrapping_mul(t2);

        //_correction
        let v15 = v_x1 >> 15;
        let corr = ((v15.wrapping_mul(v15)) >> 7)
            .wrapping_mul(self.dig_h1 as i32) >> 4;
        v_x1 = v_x1.wrapping_sub(corr);

        //_clamp of border
        v_x1 = v_x1.clamp(0, 419430300);

        v_x1 >> 12
    }

    // ---- Aufgabe 6: Getter ----
    pub fn get_temperature(&self) -> f64 { self.t as f64 / 100.0 }  // °C
    pub fn get_pressure(&self)    -> f64 { self.p as f64 / 100.0 }  // hPa
    pub fn get_humidity(&self)    -> f64 { self.c as f64 / 100.0 }  // %

}


impl Bme280 {
    /// Testet die drei Kompensationsfunktionen gegen Tabelle 2 + Tabelle 3.
    /// Stellt danach über init() die echten Sensorkoeffizienten wieder her.
    pub async fn test_compensation(&mut self) {
        // ---- Tabelle 2: temporäre Koeffizienten ----
        self.dig_t1 = 28679;  self.dig_t2 = 26604;  self.dig_t3 = 50;
        self.dig_p1 = 36428;  self.dig_p2 = -10625; self.dig_p3 = 3024;
        self.dig_p4 = 4704;   self.dig_p5 = -85;    self.dig_p6 = -7;
        self.dig_p7 = 11700;  self.dig_p8 = -11800; self.dig_p9 = 5000;
        self.dig_h1 = 75;     self.dig_h2 = 363;    self.dig_h3 = 0;
        self.dig_h4 = 317;    self.dig_h5 = 50;     self.dig_h6 = 30;

        // ---- Tabelle 3: (adc_t, adc_p, adc_h, t_fine_soll, t_soll, p_q248_soll, h_q2210_soll) ----
        let cases: [(i32, i32, i32, i32, i32, i64, i32); 5] = [
            (500000, 390000, 28000,  66799, 1305, 25104148, 43448),
            (500000, 370000, 29000,  66799, 1305, 25971653, 49021),
            (520000, 370000, 29000,  99281, 1939, 26245535, 49177),
            (540000, 370000, 29000, 131765, 2574, 26520729, 49306),
            (540000, 350000, 30000, 131765, 2574, 27407369, 55032),
        ];

        for (i, &(adc_t, adc_p, adc_h, tf_soll, t_soll, p_soll, h_soll)) in cases.iter().enumerate() {
            let t     = self.compensate_t(adc_t);
            let tf    = self.t_fine;
            let p     = self.compensate_p(adc_p);
            let h     = self.compensate_h(adc_h);

            // Umrechnung wie in Aufgabe 6
            let p_pa  = p >> 8;
            let h_001 = (((h as i64) * 25) + 128) >> 8;

            info!(
                "Case {}: t_fine={} T={} ({}°C) P_Q248={} ({} Pa, {}.{} hPa) H_Q2210={} ({} -> {}.{} %)",
                i + 1,
                tf, t, t as f64 / 100.0,
                p, p_pa, p_pa / 100, (p_pa % 100) / 10,
                h, h_001, h_001 / 100, (h_001 % 100) / 10
            );

            // Automatische Prüfung gegen Tabelle 3
            assert_eq!(tf, tf_soll, "Case {}: t_fine falsch", i + 1);
            assert_eq!(t,  t_soll,  "Case {}: Temperatur falsch", i + 1);
            assert_eq!(p,  p_soll,  "Case {}: Luftdruck falsch", i + 1);
            assert_eq!(h,  h_soll,  "Case {}: Luftfeuchtigkeit falsch", i + 1);
        }

        info!("Alle 5 Kompensations-Testfälle erfolgreich!");

        // ---- Echte Sensorkoeffizienten wiederherstellen ----
        self.init().await;
        info!("Echte Kalibrierdaten neu geladen");
    }
}
