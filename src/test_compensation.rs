//! Standalone test of the compensation functions.
//! Uses only pure functions and reference data — no BME280 hardware needed.

use defmt::info;
use crate::bme280::calibration::CalibrationData;
use crate::bme280::compensation::{compensate_h, compensate_p, compensate_t};

pub fn run() {
    // Tabelle 2: temporary reference coefficients
    let cal = CalibrationData {
        dig_t1: 28679, dig_t2: 26604, dig_t3: 50,
        dig_p1: 36428, dig_p2: -10625, dig_p3: 3024,
        dig_p4: 4704,  dig_p5: -85,    dig_p6: -7,
        dig_p7: 11700, dig_p8: -11800, dig_p9: 5000,
        dig_h1: 75,    dig_h2: 363,    dig_h3: 0,
        dig_h4: 317,   dig_h5: 50,     dig_h6: 30,
    };

    // Tabelle 3: (adc_t, adc_p, adc_h, t_fine_soll, t_soll, p_q248_soll, h_q2210_soll)
    let cases: [(i32, i32, i32, i32, i32, i64, i32); 5] = [
        (500000, 390000, 28000,  66799, 1305, 25104148, 43448),
        (500000, 370000, 29000,  66799, 1305, 25971653, 49021),
        (520000, 370000, 29000,  99281, 1939, 26245535, 49177),
        (540000, 370000, 29000, 131765, 2574, 26520729, 49306),
        (540000, 350000, 30000, 131765, 2574, 27407369, 55032),
    ];

    for (i, &(adc_t, adc_p, adc_h, tf_soll, t_soll, p_soll, h_soll)) in cases.iter().enumerate() {
        let (tf, t) = compensate_t(adc_t, &cal);
        let p = compensate_p(adc_p, tf, &cal);
        let h = compensate_h(adc_h, tf, &cal);

        info!("Case {}: t_fine={} T={} P_Q248={} H_Q2210={}", i + 1, tf, t, p, h);

        assert_eq!(tf, tf_soll, "Case {}: t_fine falsch", i + 1);
        assert_eq!(t,  t_soll,  "Case {}: Temperatur falsch", i + 1);
        assert_eq!(p,  p_soll,  "Case {}: Luftdruck falsch", i + 1);
        assert_eq!(h,  h_soll,  "Case {}: Luftfeuchtigkeit falsch", i + 1);
    }

    info!("Alle 5 Kompensations-Testfälle erfolgreich!");
}