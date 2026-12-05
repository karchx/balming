use super::telegram::TelegramBot;
use super::weather::Weather;
use crate::state_machine::app_context::AppEvent;
use esp_idf_hal::{cpu::Core, task::thread::ThreadSpawnConfiguration};
use std::{
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

pub fn spawn_weather_telegram_worker(
    token: String,
    allowed_chat_id: i64,
    cfg_lat: String,
    cfg_long: String,
    tx: Sender<AppEvent>,
) -> anyhow::Result<()> {
    ThreadSpawnConfiguration {
        name: Some(c"telegram_weather"),
        stack_size: 24576,
        priority: 1,
        pin_to_core: Some(Core::Core0),
        ..Default::default()
    }
    .set()?;

    let res = std::thread::Builder::new()
        .name("telegram_weather".into())
        .stack_size(24576)
        .spawn(move || {
            let mut bot = match TelegramBot::new(token) {
                Ok(b) => b,
                Err(e) => {
                    log::error!("TG: No se pudo crear cliente HTTPS: {:?}", e);
                    return;
                }
            };
            let mut weather = Weather::new(cfg_lat, cfg_long);
            let mut out = String::with_capacity(2048);
            let mut offset: i64 = 0;

            let mut last_weather: Option<Instant> = None;
            let mut weather_retry_in = Duration::from_secs(20 * 60);
            let mut force_weather = true;
            loop {
                let weather_due = force_weather
                    || last_weather
                        .map(|t| t.elapsed() >= weather_retry_in)
                        .unwrap_or(true);

                if weather_due {
                    force_weather = false;
                    match weather.fetch() {
                        Ok(update) => {
                            let _ = tx.send(AppEvent::WeatherUpdated {
                                w_code: Some(update.current.weather_code),
                                w_temp: Some(update.current.temperature_2m as f32),
                            });
                            last_weather = Some(Instant::now());
                            weather_retry_in = Duration::from_secs(20 * 60);
                        }
                        Err(e) => {
                            log::error!("Weather fetch error: {:?}", e);
                            last_weather = Some(Instant::now());
                            weather_retry_in = Duration::from_secs(60);
                        }
                    }
                }

                match bot.get_updates(offset) {
                    Ok(updates) => {
                        for update in updates {
                            offset = update.update_id + 1;
                            bot.handle_update(update, allowed_chat_id, &tx, &mut out);
                        }
                    }
                    Err(e) => {
                        log::error!("TG poll error: {:?}", e);
                        std::thread::sleep(Duration::from_secs(3));
                    }
                }
                // telegram polling timeout 10 seconds
                std::thread::sleep(Duration::from_millis(100));
            }
        });

    ThreadSpawnConfiguration::default().set()?;
    res?;
    Ok(())
}
