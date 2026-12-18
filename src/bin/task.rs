#![no_std]   // Sorgt dafür, dass statt dem Standard (std) nur der Kern (core) eingebunden wird.
#![no_main]  // Verhindert den Standardeinstieg über main() mit Aufrufparametern.


// use defmt::*;       //.für Ausgabe von Text über die Debug Probe
use defmt_rtt as _; //.für Ausgabe von Text über die Debug Probe
use embassy_executor::Spawner;  //.Zum Starten des Programms. Verteilt Zeitslots an mehrere Prozesse.
use embassy_rp::gpio::{Level, Input, Output, Pull};  //.Zum Ansteuern von GPIO Pins
use embassy_sync::channel::{Channel, Sender, Receiver};
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;
use embassy_time::Timer;  //.Zum Ansteuern von Timern
use panic_probe as _;   //.Zum Bearbeiten von Programmabstürzen


#[derive(Copy, Clone)]
enum Button { Red, Yellow, Green }

static  BUTTON_CHANNEL: Channel<ThreadModeRawMutex, Button, 3> = Channel::new();

#[embassy_executor::task(pool_size = 3)]
async fn run_button(
    mut button: Input<'static>,
    message: Button,
    channel: Sender<'static, ThreadModeRawMutex, Button, 3>,
) {
    loop {
        button.wait_for_low().await;
        Timer::after_millis(1).await;
        channel.send(message).await;
        button.wait_for_high().await;
        Timer::after_millis(1).await;
    }
}

#[embassy_executor::task]
async fn run_led(
    mut led_red: Output<'static>,
    mut led_yellow: Output<'static>,
    mut led_green: Output<'static>,
    channel: Receiver<'static, ThreadModeRawMutex, Button, 3>
) {
    loop {
        match channel.receive().await {
            Button::Red    => led_red.toggle(),
            Button::Yellow => led_yellow.toggle(),
            Button::Green  => led_green.toggle(),
        }
    }
}


#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    let led_red    = Output::new(p.PIN_10, Level::Low);
    let led_yellow = Output::new(p.PIN_11, Level::Low);
    let led_green  = Output::new(p.PIN_12, Level::Low);

    let red_button    = Input::new(p.PIN_20, Pull::Up);
    let yellow_button = Input::new(p.PIN_21, Pull::Up);
    let green_button  = Input::new(p.PIN_22, Pull::Up);

    //.Drei Button-tasks -> alle senden in denselben Kanal
    spawner.spawn(run_button(
        red_button,
        Button::Red,
    BUTTON_CHANNEL.sender()).unwrap());
    spawner.spawn(run_button(
        yellow_button,
        Button::Yellow,
        BUTTON_CHANNEL.sender()).unwrap());
    spawner.spawn(run_button(
        green_button,
        Button::Green,
        BUTTON_CHANNEL.sender()).unwrap());


    Timer::after_millis(10).await;
    
    //.LED-Task übernimmt das Weiterschalten
    spawner.spawn(run_led(
            led_red,
            led_yellow,
            led_green,
            BUTTON_CHANNEL.receiver()
        ).unwrap());

    //.Haupt-Task blockiert dauerhaft; die eigentliche Arbeit steckt in den Tasks
    core::future::pending::<()>().await;

}
