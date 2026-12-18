//! ./src/bin/run_light.rs
//! 

#![no_std]   // Sorgt dafür, dass statt dem Standard (std) nur der Kern (core) eingebunden wird.
#![no_main]  // Verhindert den Standardeinstieg über main() mit Aufrufparametern.

// use defmt::*;       //.für Ausgabe von Text über die Debug Probe
use defmt_rtt as _; //.für Ausgabe von Text über die Debug Probe
use embassy_executor::Spawner;  //.Zum Starten des Programms. Verteilt Zeitslots an mehrere Prozesse.
use embassy_futures::select::{select, Either};
use embassy_rp::gpio::{Level, Input, Output, Pull};  //.Zum Ansteuern von GPIO Pins
use embassy_sync::channel::{Channel, Sender, Receiver};
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;
use embassy_time::Timer;  //.Zum Ansteuern von Timern
use panic_probe as _;   //.Zum Bearbeiten von Programmabstürzen

#[derive(Copy, Clone)]
enum Button {
    Red,     //.Start/Stop
    Yellow,  //.Richtung umkehren
    Green,   //.Geschwindigkeit wechseln
}

static BUTTON_CHANNEL : Channel<ThreadModeRawMutex, Button, 3> = Channel::new();

//.Taste -> Nachricht. Eine Task pro Taste.
#[embassy_executor::task(pool_size = 3)]
async fn run_button(
    mut button: Input<'static>,
    message: Button,
    channel: Sender<'static, ThreadModeRawMutex, Button, 3>,
) {
    loop {
        button.wait_for_low().await;
        Timer::after_millis(1).await;         //.Entprellen
        channel.send(message).await;
        button.wait_for_high().await;
        Timer::after_millis(1).await;
    }
}

//.Lauflicht: reagiert auf Events UND tickt alle 10 ms
#[embassy_executor::task]
async fn run_light(
    mut led_red:    Output<'static>,
    mut led_yellow: Output<'static>,
    mut led_green:  Output<'static>,
    channel: Receiver<'static, ThreadModeRawMutex, Button, 3>,
) {
    let period: [u16; 3] = [25, 50, 100];     //.schnell, mittel, langsam (in 10-ms-Ticks)

    let mut running  = false;
    let mut forward  = true;
    let mut speed: usize = 1;
    let mut step: u8 = 3;                     //.3 = alle aus, 0 = rot, 1 = gelb, 2 = grün
    let mut ticks: u16 = 0;

    loop {
        //.Gleichzeitig auf den nächsten 10-ms-Tick und auf eine Tastennachricht warten
        match select(Timer::after_millis(10), channel.receive()).await {
            Either::First(_) => {
                if running {
                    ticks += 1;
                    if ticks >= period[speed] {
                        ticks = 0;
                        step = if forward { (step + 1) % 4 } else { (step + 3) % 4 };
                        led_red.set_level(if step == 0 { Level::High } else { Level::Low });
                        led_yellow.set_level(if step == 1 { Level::High } else { Level::Low });
                        led_green.set_level(if step == 2 { Level::High } else { Level::Low });
                    }
                }
            }
            Either::Second(button) => {
                match button {
                    Button::Red    => running = !running,
                    Button::Yellow => forward = !forward,
                    Button::Green  => speed = (speed + 1) % 3,
                }
            }
        }
    }
}

// Hier wird das Hauptprogramm als ein Prozess gestartet.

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

    spawner.spawn(run_button(red_button,    Button::Red,    BUTTON_CHANNEL.sender()).unwrap());
    spawner.spawn(run_button(yellow_button, Button::Yellow, BUTTON_CHANNEL.sender()).unwrap());
    spawner.spawn(run_button(green_button,  Button::Green,  BUTTON_CHANNEL.sender()).unwrap());

    spawner.spawn(run_light(led_red, led_yellow, led_green, BUTTON_CHANNEL.receiver()).unwrap());

    core::future::pending::<()>().await;
}



    // loop {
    //     // Lauflicht welches für die LEDs die Zustände rot-gelb-grün-aus durchläuft. 
    //     //.Wenn rot gedrückt wird, dann wird das Lauflicht gestartet. Wenn rot erneut gedrückt wird, dann wird das Lauflicht gestoppt.
    //     let red_now = red_button.is_low();  //.Speichert den aktuellen Zustand des roten Tasters
    //     if red_now && !red_before {  //.Wenn der Taster gerade gedrückt wurde
    //         running = !running;  //.Wechselt den Zustand des Lauflichts
    //     }
    //     red_before = red_now;  //.Speichert den aktuellen Zustand des roten Tasters für die nächste Iteration

    //     //.Wenn gelb gedrückt wird, dann wird die Reihenfolge der LEDs umgekehrt.
    //     let yellow_now = yellow_button.is_low();  //.Speichert den aktuellen Zustand des gelben Tasters
    //     if yellow_now && !yellow_before {  //.Wenn der Taster gerade gedrückt wurde
    //         forward = !forward;  //.Wechselt die Richtung des Lauflichts
    //     }
    //     yellow_before = yellow_now;

    //     // Wenn grün gedrückt wird, dann wird die Geschwindigkeit in drei Stufen geändert (schnell, mittel, langsam).
    //     let green_now = green_button.is_low();  //.Speichert den aktuellen Zustand des grünen Tasters
    //     if green_now && !green_before {  //.Wenn der Taster gerade gedrückt wurde
    //         speed = (speed + 1) % 3;  //.Wechselt die Geschwindigkeit
    //     }
    //     green_before = green_now;

    //     if running {
    //         ticks += 1; 
    //         if ticks >= period[speed] {  //.Wenn die Anzahl der Ticks größer oder gleich der aktuellen Periode ist
    //             ticks = 0;
    //             step = if forward { 
    //                 (step + 1) % 4 } 
    //                     else { (step + 3) % 4 };  //.Erhöht oder verringert den Schritt je nach Richtung und setzt ihn auf 0 zurück, wenn er 4 erreicht
    //             led_red.set_level(if step == 0 {Level::High} else {Level::Low});  //.Setzt die LED auf High, wenn der Schritt 0 ist, sonst auf Low
    //             led_yellow.set_level(if step == 1 {Level::High} else {Level::Low});
    //             led_green.set_level(if step == 2 {Level::High} else {Level::Low});
    //             }
    //     }
