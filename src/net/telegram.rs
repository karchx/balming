use std::fmt::Write as fWRite;
use std::{sync::mpsc::Sender, time::Duration};

use anyhow::{anyhow, Context};
use embedded_svc::http::client::Client as HttpClient;
use embedded_svc::io::{Read, Write};
use esp_idf_hal::{cpu::Core, task::thread::ThreadSpawnConfiguration};
use esp_idf_svc::http::client::{Configuration as HttpConfig, EspHttpConnection};
use serde::Deserialize;
use serde_json::json;

use crate::display::lang_data::{tk, TextKey};

#[derive(Debug)]
pub enum TgCommand {
    Stop,
    Test,
}

#[derive(Deserialize, Debug)]
struct TgResponse {
    ok: bool,
    result: Vec<TgUpdate>,
}

#[derive(Deserialize, Debug)]
struct TgUpdate {
    update_id: i64,
    message: Option<TgMessage>,
}

#[derive(Deserialize, Debug)]
struct TgMessage {
    chat: TgChat,
    text: Option<String>,
}

#[derive(Deserialize, Debug)]
struct TgChat {
    id: i64,
}

pub enum AppEvent {
    TelegramCommand(TgCommand),
    WeatherUpdated { temp: f32 },
}

struct TelegramBot {
    token: String,
    client: HttpClient<EspHttpConnection>,
    rx_buf: Vec<u8>,
    url_buf: String,
}

impl TelegramBot {
    fn new(token: String) -> anyhow::Result<Self> {
        let client = Self::build_client()?;
        Ok(Self {
            token,
            client,
            rx_buf: Vec::with_capacity(4096),
            url_buf: String::with_capacity(2048),
        })
    }

    fn reset_client(&mut self) -> anyhow::Result<()> {
        log::warn!("TG: Reset client HTTPS...");
        self.client = Self::build_client()?;
        Ok(())
    }

    fn build_client() -> anyhow::Result<HttpClient<EspHttpConnection>> {
        let config = HttpConfig {
            timeout: Some(Duration::from_secs(20)),
            buffer_size: Some(4096),
            buffer_size_tx: Some(2048),
            crt_bundle_attach: Some(esp_idf_svc::sys::esp_crt_bundle_attach),
            ..Default::default()
        };
        let conn = EspHttpConnection::new(&config)?;
        Ok(HttpClient::wrap(conn))
    }

    fn post_json(&mut self, method: &str, payload: &serde_json::Value) -> anyhow::Result<()> {
        self.url_buf.clear();
        let _ = write!(
            self.url_buf,
            "https://api.telegram.org/bot{}/{}",
            self.token, method
        );
        let body = serde_json::to_vec(payload)?;
        let len_str = body.len().to_string();
        let headers = [
            ("content-type", "application/json"),
            ("content-length", len_str.as_str()),
        ];

        let mut req = self.client.post(&self.url_buf, &headers)?;
        req.write_all(&body)
            .map_err(|e| anyhow!("write: {:?}", e))?;
        req.flush().map_err(|e| anyhow!("flush: {:?}", e))?;

        let mut resp = req.submit()?;
        let status = resp.status();

        Self::read_full_body(&mut resp, &mut self.rx_buf)?;

        if status != 200 {
            return Err(anyhow!("{} HTTP {}", method, status));
        }

        Ok(())
    }

    fn read_full_body(resp: &mut impl Read, out: &mut Vec<u8>) -> anyhow::Result<()> {
        out.clear();
        let mut chunk = [0u8; 512];

        loop {
            let n = resp
                .read(&mut chunk)
                .map_err(|e| anyhow!("HTTP read: {:?}", e))?;
            if n == 0 {
                break;
            }

            out.extend_from_slice(&chunk[..n]);
            if out.len() > 16 * 1024 {
                return Err(anyhow!("The response exceeds 16 KB."));
            }
        }

        Ok(())
    }

    fn send_message(&mut self, chat_id: i64, text: &str) {
        let payload = json!({
            "chat_id": chat_id,
            "text": text,
        });

        if let Err(e) = self.post_json("sendMessage", &payload) {
            log::error!("TG sendMessage failed: {:?}", e);
            let _ = self.reset_client();
        }
    }

    fn send_main_menu(&mut self, chat_id: i64) {
        let payload = json!({
            "chat_id": chat_id,
            "text": tk(TextKey::TGMenu),
            "reply_markup": {
                "keyboard": [
                    ["🎉 Celebrate", "⏹ Stop"],
                    ["▶ Play GIF", "💡 Brightness"],
                    ["📊 Status", "📃 GIF List"],
                    ["📅 Events", "🧪 Test"]
                ],
                "resize_keyboard": true
            }
        });
        if let Err(e) = self.post_json("sendMessage", &payload) {
            log::error!("TG sendMainMenu falló: {:?}", e);
        }
    }

    fn get_updates(&mut self, offset: i64) -> anyhow::Result<Vec<TgUpdate>> {
        match self.try_get_updates(offset) {
            Ok(result) => Ok(result),
            Err(e) => {
                let _ = self.reset_client();
                Err(e)
            }
        }
    }

    fn try_get_updates(&mut self, offset: i64) -> anyhow::Result<Vec<TgUpdate>> {
        self.url_buf.clear();
        let _ = write!(
            self.url_buf,
            "https://api.telegram.org/bot{}/getUpdates?offset={}&limit=2&timeout=10",
            self.token, offset
        );

        let req = self.client.get(&self.url_buf)?;
        let mut resp = req.submit()?;
        let status = resp.status();
        Self::read_full_body(&mut resp, &mut self.rx_buf)?;

        if status != 200 {
            return Err(anyhow!("getUpdates HTTP {}", status));
        }

        let parsed: TgResponse =
            serde_json::from_slice(&self.rx_buf).context("Error parsed JSON getUpdates")?;

        if !parsed.ok {
            return Err(anyhow!("Telegram API ok=false"));
        }
        Ok(parsed.result)
    }
}

fn handle_update(
    bot: &mut TelegramBot,
    update: TgUpdate,
    allowed_chat_id: i64,
    tx: &Sender<AppEvent>,
    out: &mut String,
) {
    let Some(msg) = update.message else { return };
    if msg.chat.id != allowed_chat_id {
        log::warn!(
            "TG IGNORED: chat_id={} != allowed={}",
            msg.chat.id,
            allowed_chat_id
        );
        return;
    }

    let Some(raw_text) = msg.text else {
        log::debug!("TG: no-text ignore message");
        return;
    };

    let t = raw_text.trim();

    let normalized = match t {
        "⏹ Stop" => "/stop",
        "🧪 Test" => "/test",
        "📅 Events" => "/events",
        other => other,
    };

    if normalized == "/test" {
        let _ = tx.send(AppEvent::TelegramCommand(TgCommand::Test));
        bot.send_message(
            msg.chat.id,
            "Test mode iniciado. Toca ⏹ Stop para cancelar.",
        );
    } else if normalized == "/stop" {
        let _ = tx.send(AppEvent::TelegramCommand(TgCommand::Stop));
        bot.send_message(msg.chat.id, "Regresando al reloj.");
    } else if normalized == "/events" {
        out.clear();
        let num_events = 0;
        let _ = writeln!(out, "{}", tk(TextKey::TGEvHead));

        if num_events == 0 {
            let _ = writeln!(out, " {}", tk(TextKey::TGEvEmpty));
        } else {
            // for ev in &events {
            //     let _ = writeln!(out, "  {}  [{}]  {}", ev.date, ev.ev_type, ev.message);
            // }
        }
        let _ = write!(out, "\n{}", tk(TextKey::TGEvHelp));
        bot.send_message(msg.chat.id, &out);
    } else if let Some(rest) = normalized.strip_prefix("/event add ") {
        out.clear();

        let rest = rest.trim();

        let mut chars = rest.chars();
        let is_valid_prefix =
            rest.len() >= 6 && chars.nth(2) == Some('-') && chars.nth(2) == Some(' ');

        if is_valid_prefix {
            let date = &rest[0..5];
            let mut tail = rest[6..].trim();

            let mut ev_type = "custom";

            if let Some((first_tok, after_space)) = tail.split_once(' ') {
                if first_tok == "birthday" || first_tok == "custom" {
                    ev_type = first_tok;
                    tail = after_space.trim();
                }
            } else if tail == "birthday" || tail == "custom" {
                ev_type = tail;
                tail = "";
            }

            let _ = writeln!(
                out,
                "event for date: {} message: {} with type {}",
                date, tail, ev_type
            );
            bot.send_message(msg.chat.id, &out);
        }
    } else {
        bot.send_main_menu(msg.chat.id);
    }
}

pub fn spawn_telegram_worker(
    token: String,
    allowed_chat_id: i64,
    tx: Sender<AppEvent>,
) -> anyhow::Result<()> {
    ThreadSpawnConfiguration {
        name: Some(c"telegram"),
        stack_size: 12288,
        priority: 1,
        pin_to_core: Some(Core::Core0),
        ..Default::default()
    }
    .set()?;

    std::thread::spawn(move || {
        let mut bot = match TelegramBot::new(token) {
            Ok(b) => b,
            Err(e) => {
                log::error!("TG: No se pudo crear cliente HTTPS: {:?}", e);
                return;
            }
        };

        let mut out = String::with_capacity(2048);
        let mut offset: i64 = 0;

        loop {
            match bot.get_updates(offset) {
                Ok(updates) => {
                    for update in updates {
                        offset = update.update_id + 1;
                        handle_update(&mut bot, update, allowed_chat_id, &tx, &mut out);
                    }
                }
                Err(e) => {
                    log::error!("TG poll error: {:?}", e);
                    std::thread::sleep(Duration::from_secs(3));
                }
            }
        }
    });

    ThreadSpawnConfiguration::default().set()?;
    Ok(())
}
