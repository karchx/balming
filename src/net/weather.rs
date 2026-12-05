use serde::Deserialize;
use std::fmt::Write;

use crate::net::{build_client, read_full_body};

#[derive(Deserialize, Debug)]
pub(super) struct WeatherResponse {
    pub(super) current: WeatherCurrent,
}

#[derive(Deserialize, Debug)]
pub(super) struct WeatherCurrent {
    pub(super) temperature_2m: f64,
    pub(super) weather_code: u16,
}

pub struct Weather {
    cfg_lat: String,
    cfg_long: String,
    url_buf: String,
}

impl Weather {
    pub(super) fn new(cfg_lat: String, cfg_long: String) -> Self {
        Self {
            cfg_lat,
            cfg_long,
            url_buf: String::with_capacity(256),
        }
    }

    #[inline(never)]
    pub(super) fn fetch(&mut self) -> anyhow::Result<WeatherResponse> {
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
