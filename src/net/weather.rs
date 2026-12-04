use esp_idf_hal::{cpu::Core, task::thread::ThreadSpawnConfiguration};
use serde::Deserialize;
use serde_json::json;
use std::fmt::Write;
use std::{sync::mpsc::Sender, time::Duration};

use crate::{
    millis,
    net::{build_client, read_full_body},
    state_machine::app_context::AppEvent,
};

#[derive(Deserialize, Debug)]
struct WeatherResponse {
    current: WeatherCurrent,
}

#[derive(Deserialize, Debug)]
struct WeatherCurrent {
    time: String,
    interval: u32,
    temperature_2m: f64,
    weather_code: u16,
}

struct Weather {
    w_temp: Option<f32>,
    w_code: Option<u16>,
    cfg_lat: String,
    cfg_long: String,
    url_buf: String,
}

impl Weather {
    fn new(cfg_lat: String, cfg_long: String) -> Self {
        Self {
            cfg_lat,
            cfg_long,
            w_temp: None,
            w_code: None,
            url_buf: String::with_capacity(256),
        }
    }

    fn fetch(&mut self) -> anyhow::Result<WeatherResponse> {
        self.url_buf.clear();
        let _ = write!(
            self.url_buf,
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code",
            self.cfg_lat,
            self.cfg_long
        );

        let mut body = Vec::with_capacity(512);

        {
            let mut client = build_client()?;
            let mut response = client.get(&self.url_buf)?.submit()?;

            read_full_body(&mut response, &mut body)?;
        }

        let parsed: WeatherResponse = serde_json::from_slice(&body)?;
        Ok(parsed)
    }
}

pub fn spawn_weather_worker(
    cfg_lat: String,
    cfg_long: String,
    tx: Sender<AppEvent>,
) -> anyhow::Result<()> {
    ThreadSpawnConfiguration {
        name: Some(c"weather"),
        stack_size: 12288,
        priority: 1,
        pin_to_core: Some(Core::Core0),
        ..Default::default()
    }
    .set()?;

    std::thread::spawn(move || {
        let mut last_fetch = 0;
        let mut weather = Weather::new(cfg_lat, cfg_long);

        loop {
            let due = last_fetch == 0 || millis().saturating_sub(last_fetch) > 20 * 60_000;

            if due {
                match weather.fetch() {
                    Ok(update) => {
                        let _ = tx.send(AppEvent::WeatherUpdated {
                            temp: update.current.temperature_2m as f32,
                        });
                        last_fetch = millis();
                    }
                    Err(e) => {
                        log::error!("Weather poll error: {:?}", e);
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    });

    ThreadSpawnConfiguration::default().set()?;
    Ok(())
}
