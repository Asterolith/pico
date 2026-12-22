//! Application-level sensor task: polls the BME280, validates, sends over channel

use defmt::info;
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;
use embassy_sync::channel::{Channel, Sender};
use embassy_time::Timer;

use crate::I2cBus;
use crate::bme280::Bme280;


//.Time between 2 sensor reading
pub const POLL_INTERVAL_S: u64 = 5;
//.Count for invalid measurements, until Warning
pub const INVALID_WARN_LOOPS: u64 = 10;

//.Measage from sensor task to the recipient
#[derive(Clone, Copy, defmt::Format)]
pub struct Message {
    pub t: f64,   // °C
    pub p: f64,   // hPa
    pub h: f64,   // %
}

//.Globaler Kanal; Kapazität 1 reicht bei 5-s-Messung.
pub static SENSOR_CHANNEL: Channel<ThreadModeRawMutex, Message, 1> = Channel::new();

//.sensor task: init Bme280, polling and send the valid values
#[embassy_executor::task]
pub async fn run_sensor(
    i2c: &'static I2cBus,
    address: u8,
    channel: Sender<'static, ThreadModeRawMutex, Message, 1>,
) {
    let mut sensor = Bme280::new(i2c, address).await;
    sensor.init().await;
    info!("BME280 bereit");

    let mut consecutive_invalid = 0;
    let mut was_valid = true;

    loop {
        match sensor.read_all().await {
            Ok(()) => {
                if !was_valid {
                    info!("Sensor: funktioniert wieder");
                }
                consecutive_invalid = 0;
                was_valid = true;

                let msg = Message { 
                    t: sensor.get_temperature(),
                    p: sensor.get_pressure(),
                    h: sensor.get_humidity(),
                };
            channel.send(msg).await;
            } 
            Err(reason) => {
                consecutive_invalid += 1;
                if consecutive_invalid == 1 {
                    info!("Sensor: Messung verworfen - Grund: {}", reason);
                }
                if consecutive_invalid == INVALID_WARN_LOOPS  {
                    info!("Sensor: {} s ungültig - möglicher Defekt",
                        (&INVALID_WARN_LOOPS - 1) * POLL_INTERVAL_S);
                    }
                was_valid = false;
            }
        }
        Timer::after_secs(POLL_INTERVAL_S).await;
    }
}
