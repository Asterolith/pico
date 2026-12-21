//! src/bin/main.rs

#![no_std]
#![no_main]

use defmt_rtt as _;
use defmt::info;
use embassy_executor::Spawner;
use embassy_rp::{bind_interrupts, i2c};
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::peripherals::I2C0;
use embassy_sync::blocking_mutex::raw::{ThreadModeRawMutex};
use embassy_sync::channel::{Channel, Sender};
use embassy_sync::mutex::Mutex;
use embassy_time::Timer;
use static_cell::StaticCell;
use panic_probe as _;

//.import from bin
use pico::I2cBus;
use pico::bme280::Bme280;
use pico::light::{Button, BUTTON_CHANNEL, run_button, run_light};

const MEASUREMENT_TIME_S: u64 = 5;

bind_interrupts!(struct Irqs {
    I2C0_IRQ        => i2c::InterruptHandler<I2C0>;
    // IO_IRQ_BANK0 => gpio::InterruptHandler<peripherals::PIN_20>,
    //                 gpio::InterruptHandler<peripherals::PIN_21>,
    //                 gpio::InterruptHandler<peripherals::PIN_22>;
});

// pub type I2cBus = Mutex<NoopRawMutex, i2c::I2c<'static, I2C0, i2c::Async>>;
static I2C_BUS: StaticCell<I2cBus> = StaticCell::new();
/// Globaler Kanal; Kapazität 1 reicht bei 1-Hz-Messung.
static SENSOR_CHANNEL: Channel<ThreadModeRawMutex, Message, 1> = Channel::new();

#[derive(Copy, Clone)]
pub struct Message {
    pub t: f64,   // °C
    pub p: f64,   // hPa
    pub h: f64,   // %
}


/// Sensor-Task: initialisiert den BME280 und sendet 1×/s eine Message.
#[embassy_executor::task]
async fn run_sensor(
    i2c: &'static I2cBus,
    address: u8,
    channel: Sender<'static, ThreadModeRawMutex, Message, 1>,
) {
    let mut sensor = Bme280::new(i2c, address).await;
    sensor.init().await;
    info!("BME280 bereit");
    // info!("cal T1={} T2={} T3={}", sensor.cal.dig_t1, sensor.cal.dig_t2, sensor.cal.dig_t3);
    // info!("cal P1={} P2={} P3={}", sensor.cal.dig_p1, sensor.cal.dig_p2, sensor.cal.dig_p3);
    // info!("cal H1={} H2={} H3={}", sensor.cal.dig_h1, sensor.cal.dig_h2, sensor.cal.dig_h3);

    let mut consecutive_invalid: u32 = 0;
    loop {
        let valid = sensor.read_all().await;

        if valid {
            consecutive_invalid = 0;
            // if !was_valid { info!("Sensor: wieder funktioniert");
            // }
            let msg = Message { 
                t: sensor.get_temperature(),
                p: sensor.get_pressure(),
                h: sensor.get_humidity(),
            };
            channel.send(msg).await;
        } else {
            consecutive_invalid += 1;
            if consecutive_invalid == 1{
                info!("Sensor: ungültige Messung - Werte werden verworfen");
            }
            if consecutive_invalid == 120 {
                info!("Sensor: 120s ungültig - möglicher Defekt");
            }
        }
        Timer::after_secs(MEASUREMENT_TIME_S).await;
    }
}


#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    let mut i2c_config = i2c::Config::default();
    i2c_config.frequency = 50_000;   // 100 kHz (Standard) 50k slower

    // --- I2C + BME280 ---
    let i2c_bus_direct = i2c::I2c::new_async(
        p.I2C0, p.PIN_5, p.PIN_4,
        Irqs, i2c_config,
        );

    // let i2c_bus = I2C_BUS.init(Mutex::new(i2c_bus_direct));
    // // ---- Sensor-Task ----
    // spawner.spawn(run_sensor(i2c_bus, 0x76_u8, SENSOR_CHANNEL.sender()).unwrap());
    
    // =========================================
    // &'static mut → &'static (koerziert, danach Copy)
    let i2c_bus: &'static I2cBus = I2C_BUS.init(Mutex::new(i2c_bus_direct));

    // ===== TEMPORÄR: Kompensations-Test =====
    pico::test_compensation::run();
    // =========================================

    // ---- Sensor-Task ----
    spawner.spawn(run_sensor(i2c_bus, 0x76_u8, SENSOR_CHANNEL.sender()).unwrap());


    // --- LEDs ---
    let led_red    = Output::new(p.PIN_10, Level::Low);
    let led_yellow = Output::new(p.PIN_11, Level::Low);
    let led_green  = Output::new(p.PIN_12, Level::Low);

    // --- Buttons ---
    let red_button    = Input::new(p.PIN_20, Pull::Up);
    let yellow_button = Input::new(p.PIN_21, Pull::Up);
    let green_button  = Input::new(p.PIN_22, Pull::Up);

    // --- Tasks spawnen ---
    spawner.spawn(run_button(
        red_button, Button::Red, BUTTON_CHANNEL.sender()).unwrap());
    spawner.spawn(run_button(
        yellow_button, Button::Yellow, BUTTON_CHANNEL.sender()).unwrap());
    spawner.spawn(run_button(
        green_button, Button::Green, BUTTON_CHANNEL.sender()).unwrap());
    spawner.spawn(run_light(
        led_red, led_yellow, led_green, BUTTON_CHANNEL.receiver()).unwrap());

    // ---- Empfangs-Schleife in main ----
    let receiver = SENSOR_CHANNEL.receiver();
    loop {
        let msg = receiver.receive().await;
        info!("T={} °C   P={} hPa   H={} %", msg.t, msg.p, msg.h);
    }
    
    // Haupt-Task am Leben halten
    // core::future::pending::<()>().await;
}