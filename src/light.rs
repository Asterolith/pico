//! src/light.rs
//! Button-Entprellung, Channel und Lauflicht-Tasks.
//! 

use embassy_executor::task;
use embassy_futures::select::{select,Either};
use embassy_rp::gpio::{Input, Level, Output};
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;
use embassy_sync::channel::{Channel, Receiver, Sender};
use embassy_time::Timer;


#[derive(Copy,Clone)]
pub enum Button {
    Red,
    Yellow,
    Green,
}

pub static BUTTON_CHANNEL: Channel<ThreadModeRawMutex, Button, 3> = Channel::new();


//_Taste
#[task(pool_size = 3)]
pub async fn run_button(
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


#[task]
pub async fn run_light(
    mut led_red:    Output<'static>,
    mut led_yellow: Output<'static>,
    mut led_green:  Output<'static>,
    channel: Receiver<'static, ThreadModeRawMutex, Button, 3>,
) {
    let period: [u16; 3]  = [25, 50, 100];
    let mut running = false;
    let mut forward = true;
    let mut speed: usize  = 1;
    let mut step: u8     = 3;
    let mut ticks: u16    = 0;

    loop {
        match select(Timer::after_millis(10), channel.receive()).await {
            Either::First(_) => {
                if running {
                    ticks += 1;
                    if ticks >= period[speed] {
                        ticks = 0;
                        step = if forward { (step + 1)%4 } else { (step + 3)%4 };
                        led_red.set_level(if step == 0 { Level::High} else { Level::Low });
                        led_yellow.set_level(if step == 1 { Level::High} else { Level::Low });
                        led_green.set_level(if step == 2 { Level::High} else { Level::Low });
                    }
                }
            }
            Either::Second(button) => match button {
                Button::Red => running = !running,
                Button::Yellow => forward = !forward,
                Button::Green => speed = (speed + 1)%3,
            }
        }
    }
}
