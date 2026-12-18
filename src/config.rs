

// const REG_CTRL_HUM: u8 = 0xF2;
// const REG_CTRL_MEAS: u8 = 0xF4;
// const REG_CONFIG: u8 = 0xF5;

// const CTRL_HUM_OSRS_1: u8 = 0x01;
// const CTRL_MEAS_SLEEP: u8 = 0x24;
// const CTRL_MEAS_NORMAL: u8 = 0x27;
// const CONFIG_500MS_NO_FILTER_I2C: u8 = 0x80;


// async fn configure(&mut self) {
//     // 1. Sensor in Sleep mode setzen
//     self.write_u8(REG_CTRL_MEAS, CTRL_MEAS_SLEEP).await;

//     // 2. Feuchtigkeits-Oversampling ×1
//     self.write_u8(REG_CTRL_HUM, CTRL_HUM_OSRS_1).await;

//     // 3. 500 ms Standby, Filter aus, I²C
//     self.write_u8(REG_CONFIG, CONFIG_500MS_NO_FILTER_I2C).await;

//     // 4. Normal mode mit ×1 für Temperatur und Druck
//     self.write_u8(REG_CTRL_MEAS, CTRL_MEAS_NORMAL).await;
// }