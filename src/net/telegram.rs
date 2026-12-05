use std::fmt::Write as fWRite;
use std::sync::mpsc::Sender;

use anyhow::{anyhow, Context};
use embedded_svc::http::client::Client as HttpClient;
use embedded_svc::io::Write;
use esp_idf_svc::http::client::EspHttpConnection;
use serde::Deserialize;
use serde_json::json;

use crate::display::lang_data::{tk, TextKey};
use crate::net::{build_client, read_full_body};
use crate::state_machine::app_context::{AppEvent, TgCommand};

#[derive(Deserialize, Debug)]
struct TgResponse {
    ok: bool,
    result: Vec<TgUpdate>,
}

#[derive(Deserialize, Debug)]
pub struct TgUpdate {
    pub update_id: i64,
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

pub struct TelegramBot {
    token: String,
    client: HttpClient<EspHttpConnection>,
    rx_buf: Vec<u8>,
    url_buf: String,
}

impl TelegramBot {
    pub fn new(token: String) -> anyhow::Result<Self> {
        let client = build_client()?;
        Ok(Self {
            token,
            client,
            rx_buf: Vec::with_capacity(4096),
            url_buf: String::with_capacity(2048),
        })
    }

    fn reset_client(&mut self) -> anyhow::Result<()> {
        log::warn!("TG: Reset client HTTPS...");
        self.client = build_client()?;
        Ok(())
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

        read_full_body(&mut resp, &mut self.rx_buf)?;

        if status != 200 {
            return Err(anyhow!("{} HTTP {}", method, status));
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

    pub fn get_updates(&mut self, offset: i64) -> anyhow::Result<Vec<TgUpdate>> {
        match self.try_get_updates(offset) {
            Ok(result) => Ok(result),
            Err(e) => {
                let _ = self.reset_client();
                Err(e)
            }
        }
    }

    #[inline(never)]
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
        read_full_body(&mut resp, &mut self.rx_buf)?;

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

    pub fn handle_update(
        &mut self,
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
            self.send_message(
                msg.chat.id,
                "Test mode iniciado. Toca ⏹ Stop para cancelar.",
            );
        } else if normalized == "/stop" {
            let _ = tx.send(AppEvent::TelegramCommand(TgCommand::Stop));
            self.send_message(msg.chat.id, "Regresando al reloj.");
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
            self.send_message(msg.chat.id, &out);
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
                self.send_message(msg.chat.id, &out);
            }
        } else {
            self.send_main_menu(msg.chat.id);
        }
    }
}
