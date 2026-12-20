//! Integer compensation formulas from the BME280 datasheet (§4.2.3).
//! Pure math – no I²C, no state, no hardware.

use super::calibration::CalibrationData;

//.Compensate raw temperature.
//.Returns `(t_fine, temperature)` – `temperature` in 0,01 °C.
//.`t_fine` is needed for P and H compensation.
pub fn compensate_t(adc_t: i32, cal: &CalibrationData) -> (i32, i32) {
    let var1 = (((adc_t >> 3) - ((cal.dig_t1 as i32) << 1))
        .wrapping_mul(cal.dig_t2 as i32)) >> 11;

    let t4 = (adc_t >> 4) - (cal.dig_t1 as i32);
    let var2 = ((t4.wrapping_mul(t4)) >> 12)
        .wrapping_mul(cal.dig_t3 as i32) >> 14;

    let t_fine = var1 + var2;
    let t = t_fine.wrapping_mul(5).wrapping_add(128) >> 8;
    (t_fine, t)
}

//.Compensate raw pressure. Returns Q24.8 (Pa × 256).
pub fn compensate_p(adc_p: i32, t_fine: i32, cal: &CalibrationData) -> i64 {
    let mut var1 = (t_fine as i64) - 128_000;
    let mut var2 = var1 * var1 * (cal.dig_p6 as i64);
    var2 = var2 + ((var1 * (cal.dig_p5 as i64)) << 17);
    var2 = var2 + ((cal.dig_p4 as i64) << 35);

    var1 = ((var1 * var1 * (cal.dig_p3 as i64)) >> 8)
        + ((var1 * (cal.dig_p2 as i64)) << 12);
    var1 = ((((1_i64) << 47) + var1) * (cal.dig_p1 as i64)) >> 33;

    if var1 == 0 { return 0; }

    let mut p = 1048576 - (adc_p as i64);
    p = (((p << 31) - var2) * 3125) / var1;
    var1 = ((cal.dig_p9 as i64) * (p >> 13) * (p >> 13)) >> 25;
    var2 = ((cal.dig_p8 as i64) * p) >> 19;
    ((p + var1 + var2) >> 8) + ((cal.dig_p7 as i64) << 4)
}

//.Compensate raw humidity. Returns Q22.10 (%RH × 1024).
pub fn compensate_h(adc_h: i32, t_fine: i32, cal: &CalibrationData) -> i32 {
    let mut v_x1 = t_fine - 76800;

    let t1 = ((adc_h << 14)
        .wrapping_sub((cal.dig_h4 as i32) << 20)
        .wrapping_sub((cal.dig_h5 as i32).wrapping_mul(v_x1))
        .wrapping_add(16384)) >> 15;

    let a = (v_x1.wrapping_mul(cal.dig_h6 as i32)) >> 10;
    let b = ((v_x1.wrapping_mul(cal.dig_h3 as i32)) >> 11).wrapping_add(32768);
    let c = (a.wrapping_mul(b)) >> 10;
    let d = c.wrapping_add(2097152);
    let e = d.wrapping_mul(cal.dig_h2 as i32);
    let t2 = e.wrapping_add(8192) >> 14;

    v_x1 = t1.wrapping_mul(t2);

    let v15 = v_x1 >> 15;
    let corr = ((v15.wrapping_mul(v15)) >> 7)
        .wrapping_mul(cal.dig_h1 as i32) >> 4;
    v_x1 = v_x1.wrapping_sub(corr);

    v_x1 = v_x1.clamp(0, 419430300);
    v_x1 >> 12
}