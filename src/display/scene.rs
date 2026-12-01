use core::fmt::Write;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::Point,
    mono_font::MonoTextStyle,
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, Rectangle},
    text::{Baseline, Text, TextStyleBuilder},
};
use heapless::String;

use super::Display;
use crate::{
    config::defaults::PANEL_W,
    display::{
        color565,
        lang_data::{tk, TextKey},
        textdraw::{self, TextSize},
        C_DATE,
    },
    esp_random, millis,
};

const WAVE_LUT: [i16; 32] = [
    0, 1, 2, 2, 3, 3, 4, 4, 4, 4, 4, 3, 3, 2, 2, 1, 0, -1, -2, -2, -3, -3, -4, -4, -4, -4, -4, -3,
    -3, -2, -2, -1,
];

const BY_LUT: [i8; 16] = [0, 1, 1, 2, 2, 2, 1, 1, 0, -1, -1, -2, -2, -2, -1, -1];

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sprite {
    Frog = 0,
    Ghost,
}

impl Sprite {
    pub const ALL: [Sprite; 2] = [Sprite::Frog, Sprite::Ghost];

    pub fn random(rng: impl FnMut() -> u32) -> Option<Self> {
        let mut rng = rng;
        if rng() % 2 == 0 {
            None
        } else {
            let idx = (rng() as usize) % Self::ALL.len();
            Some(Self::ALL[idx])
        }
    }

    fn spr_frog(self, display: &mut Display, x: i16, y: i16, frame: u32, acting: bool) {
        let g = color565(120, 210, 120).into_storage();
        let d = color565(70, 160, 80).into_storage();
        let tongue = color565(255, 130, 150).into_storage();

        if acting {
            let flick = (frame / 4) % 6;
            let tl = if flick < 3 {
                flick * 3
            } else {
                (6 - flick) * 3
            };

            display.fill_rect(x + 1, y - 4, 6, 4, g);
            display.draw_pixel(x + 1, y - 5, color565(60, 100, 190).into_storage());
            display.draw_pixel(x + 5, y - 5, color565(60, 100, 190).into_storage());
            if tl > 0 {
                display.draw_fast_hline(x + 6, y - 2, tl as i16, tongue)
            };
            display.draw_pixel(x, y, g);
            display.draw_pixel(x + 7, y, g);
            return;
        }

        let hop = if (frame / 4) % 3 == 0 { 3 } else { 0 };
        let y = y - hop;
        display.fill_rect(x + 1, y - 4, 6, 4, g);
        display.draw_pixel(x + 1, y - 5, g);
        display.draw_pixel(x + 5, y - 5, g);
        display.draw_pixel(x + 1, y - 5, color565(240, 255, 240).into_storage());
        display.draw_pixel(x + 5, y - 5, color565(240, 255, 240).into_storage());
        display.draw_pixel(x + 1, y - 5, color565(60, 100, 190).into_storage());
        display.draw_pixel(x + 5, y - 5, color565(60, 100, 190).into_storage());
        display.draw_fast_hline(x + 2, y - 2, 3, d);
        if hop > 0 {
            display.draw_pixel(x, y - 1, g);
            display.draw_pixel(x + 7, y - 1, g);
        } else {
            display.draw_pixel(x, y, g);
            display.draw_pixel(x + 7, y, g);
        }
    }

    fn spr_ghost(self, display: &mut Display, x: i16, y: i16, frame: u32, acting: bool) {
        let g = color565(225, 225, 245).into_storage();
        let e = color565(30, 35, 80).into_storage();

        if acting {
            // spin a playful "boo" loop
            let spin = (frame / 4) % 4;
            let wob = if spin == 1 || spin == 3 { 1 } else { 0 };
            display.fill_round_rect(x + 1 - wob, y - 8, 6, 6, 2, g);
            display.fill_rect(x + 1 - wob, y - 3, 6, 2, g);
            display.draw_pixel(x + 3 - wob, y - 6, e);
            display.draw_pixel(x + 5 - wob, y - 6, e);
            return;
        }
        let bob = if (frame / 5) % 2 > 0 { 1 } else { 0 };
        let y = y - bob;

        let (c1, c2) = if (frame / 3) % 2 > 0 { (g, 0) } else { (0, g) };

        display.fill_round_rect(x + 1, y - 7, 6, 6, 2, g);
        display.fill_rect(x + 1, y - 2, 6, 2, g);

        for (dx, color) in [(1, c1), (3, c2), (5, c1)] {
            display.draw_pixel(x + dx, y, color);
        }

        display.draw_pixel(x + 3, y - 5, e);
        display.draw_pixel(x + 5, y - 5, e);
    }

    pub fn draw(self, display: &mut Display, x: i16, y: i16, frame: u32, acting: bool) {
        match self {
            Sprite::Frog => self.spr_frog(display, x, y, frame, acting),
            Sprite::Ghost => self.spr_ghost(display, x, y, frame, acting),
        }
    }
}

pub struct ClockView {
    pub is_24h: bool,
    frame_no: u32,
    scene_acting: bool,
    scene_x: i32,
    scene_x2: i32,
    scene_act_until: u32,
    active_sprite: Option<Sprite>,
    next_scene_at: u32,
    next_night_flutter_at: u32,
    scene_event: bool,
    night_flutter_on: bool,
    night_flutter_x: i16,
}

impl ClockView {
    pub fn new(is_24h: bool) -> Self {
        Self {
            is_24h,
            frame_no: 0,
            scene_acting: false,
            scene_x: -16,
            scene_x2: 0,
            scene_act_until: 0,
            active_sprite: None,
            next_scene_at: 15000,
            next_night_flutter_at: 20000,
            scene_event: false,
            night_flutter_on: false,
            night_flutter_x: -6,
        }
    }

    pub fn draw_cat(&mut self, display: &mut Display, x: i16, y: i16, c: u16) {
        display.fill_rect(x, y + 2, 6, 2, c); // body
        display.fill_rect(x + 4, y, 3, 3, c); // head
        display.draw_pixel(x + 4, y - 1, c); // ears
        display.draw_pixel(x + 6, y - 1, c);
        display.draw_pixel(x - 1, y + 1, c); // tail tip
        display.draw_pixel(x - 1, y + 2, c);
    }

    pub fn draw_walk_cat(
        &mut self,
        display: &mut Display,
        x: i16,
        mut y: i16,
        c: u16,
        step_a: u32,
        jump: i32,
    ) {
        const FACE: Rgb565 = color565(255, 225, 235);
        let face_raw = FACE.into_storage();
        const EYE: Rgb565 = color565(160, 100, 190);
        let eye_raw = EYE.into_storage();
        const NOSE: Rgb565 = color565(255, 120, 150);
        let nose_raw = NOSE.into_storage();

        y -= jump as i16;

        // curved tail sweeping up behind
        display.draw_pixel(x, y - 2, c);
        display.draw_pixel(x - 1, y - 3, c);
        display.draw_pixel(x - 1, y - 5, c);
        display.draw_pixel(x, y - 6, c);
        display.draw_pixel(x + 1, y - 6, c);
        // body (arched back)
        display.fill_rect(x + 1, y - 3, 7, 3, c);
        display.draw_fast_hline(x + 2, y - 4, 5, c); // hump of the back
                                                     // head
        display.fill_rect(x + 7, y - 5, 4, 4, c);
        display.draw_pixel(x + 10, y - 2, face_raw); // muzzle
        display.draw_pixel(x + 9, y - 2, face_raw);
        // pointy ears
        display.draw_pixel(x + 7, y - 6, c);
        display.draw_pixel(x + 10, y - 6, c);
        // eyes + nose
        display.draw_pixel(x + 8, y - 4, eye_raw);
        display.draw_pixel(x + 10, y - 4, eye_raw);
        display.draw_pixel(x + 11, y - 3, nose_raw);

        display.draw_pixel(x + 12, y - 2, face_raw);

        if jump > 0 {
            display.draw_pixel(x + 2, y, c);
            display.draw_pixel(x + 6, y, c);
        } else if step_a > 0 {
            display.draw_fast_vline(x + 2, y, 2, c);
            display.draw_fast_vline(x + 6, y, 2, c);
        } else {
            display.draw_fast_vline(x + 3, y, 2, c);
            display.draw_fast_vline(x + 5, y, 2, c);
        }
    }

    pub fn draw_z(&mut self, display: &mut Display, x: i16, y: i16, c: u16) {
        display.draw_fast_hline(x, y, 3, c);
        display.draw_pixel(x + 1, y + 1, c);
        display.draw_fast_hline(x, y + 2, 3, c);
    }

    // draw_flutter friend: bird(day) / bat (night)
    pub fn draw_flutter(&mut self, display: &mut Display, x: i16, y: i16, f: u32, _night: bool) {
        let body = color565(95, 70, 125).into_storage();
        let wing = color565(65, 50, 90).into_storage();

        let idx = (f & 15) as usize;
        let by: i16 = y + BY_LUT[idx] as i16;
        let up = (f & 2) != 0; // also = (f / 2) % 2;

        display.draw_pixel(x, by, body);

        if up {
            display.draw_pixel(x - 1, by - 1, wing);
            display.draw_pixel(x - 2, by, wing);
            display.draw_pixel(x + 1, by - 1, wing);
            display.draw_pixel(x + 2, by, wing);
        } else {
            display.draw_pixel(x - 1, by, wing);
            display.draw_pixel(x - 2, by + 1, wing);
            display.draw_pixel(x + 1, by, wing);
            display.draw_pixel(x + 2, by + 1, wing);
        }
    }

    pub fn draw_ambient(&mut self, display: &mut Display, hour: u8, min: u8, _sec: u8) {
        const TOP: i32 = 22;
        const BOT: i32 = 45;
        let mins = (hour as i32) * 60 + (min as i32);
        let day = mins >= 360 && mins < 1110;
        let night = hour >= 19 || hour < 5;

        const SUN: Rgb565 = color565(255, 214, 90);
        const SUNST: Rgb565 = color565(255, 150, 110); // sunset orange
        const MOON: Rgb565 = color565(225, 228, 240);
        const STAR: Rgb565 = color565(190, 200, 230);
        const CATC: Rgb565 = color565(255, 170, 190);
        const ZZZ: Rgb565 = color565(150, 160, 200);

        let cel_x: i32;
        if day {
            let p: f32 = (mins as f32 - 360.0) / 750.0;
            let sx: i32 = 3 + ((p * 57.0) as i32);
            let sy: i32 = BOT - 3 - ((p * std::f32::consts::PI).sin() * 14.0) as i32;
            cel_x = sx;

            let color = if mins > 1020 { SUNST } else { SUN };
            let _ = Circle::with_center(Point::new(sx, sy), 7)
                .into_styled(PrimitiveStyle::with_fill(color))
                .draw(display);

            let ray = (self.frame_no & 8) != 0; // also (x / N) % 2 == 1 gentle ray shimmer
            if ray {
                let sun_raw = SUN.into_storage();
                display.draw_pixel(sx as i16, (sy - 5) as i16, sun_raw);
                display.draw_pixel((sx - 5) as i16, sy as i16, sun_raw);
                display.draw_pixel((sx + 5) as i16, sy as i16, sun_raw);
                display.draw_pixel(sx as i16, (sy + 5) as i16, sun_raw);
            }
        } else {
            let nm: i32 = if mins >= 1140 {
                mins - 1140
            } else {
                mins + 300
            };
            let p: f32 = nm as f32 / 660.0;
            let mx: i32 = 3 + ((p * 57.0) as i32);
            let my: i32 = BOT - 8 - ((p * std::f32::consts::PI).sin() * 12.0) as i32;
            cel_x = mx;
            let _ = Circle::with_center(Point::new(mx, my), 7)
                .into_styled(PrimitiveStyle::with_fill(MOON))
                .draw(display);

            let _ = Circle::with_center(Point::new(mx + 2, my - 1), 7)
                .into_styled(PrimitiveStyle::with_fill(Rgb565::BLACK))
                .draw(display);
        }

        if night {
            const SXS: [i16; 12] = [5, 12, 20, 27, 34, 41, 48, 56, 60, 16, 37, 52];
            const SYS: [i16; 12] = [23, 28, 22, 32, 25, 36, 24, 30, 38, 40, 41, 35];
            let star_raw = STAR.into_storage();

            for i in 0..12 {
                let n = ((self.frame_no / 5) + (i as u32) * 3) % 7;
                if n < 4 {
                    display.draw_pixel(SXS[i], SYS[i], star_raw);
                }
            }

            let zzz_raw = ZZZ.into_storage();
            let bot_i16 = BOT as i16;
            self.draw_cat(display, 5, bot_i16 - 4, CATC.into_storage());
            let zp = ((self.frame_no / 12) % 3) as i16;
            self.draw_z(display, 15, bot_i16 - 7 - zp * 2, zzz_raw);
            if zp == 2 {
                self.draw_z(display, 19, bot_i16 - 13, zzz_raw);
            }
        }

        if !night {
            if !self.scene_event {
                if millis() > self.next_scene_at {
                    let r = esp_random() % 100;
                    if r < 45 {
                        self.scene_event = true;

                        self.scene_x = -16;
                        self.scene_x2 = (PANEL_W as i32) + 16;
                        self.scene_acting = false;
                        self.active_sprite = Sprite::random(|| esp_random());
                    // sceneActUntil = 0;
                    // duoPhase = 0;
                    } else {
                        self.next_scene_at = millis() + 5_000;
                    }
                }
                return;
            }

            let pause_pt = (22 + (esp_random() % 12) - (esp_random() % 12)) as i32;
            if !self.scene_acting && self.scene_x < pause_pt {
                self.scene_x += 1
            };

            if !self.scene_acting && self.scene_x >= pause_pt && (self.frame_no % 173) < 45 {
                self.scene_acting = true;
                self.scene_act_until = millis() + 2600;
            }

            if self.frame_no % 60 == 0 {
                log::info!("Acitve sprinte {:?}", { self.active_sprite });
            }
            if let Some(sprite) = self.active_sprite {
                sprite.draw(
                    display,
                    self.scene_x as i16,
                    BOT as i16,
                    self.frame_no,
                    self.scene_acting,
                );
            } else {
                let jump = if self.scene_acting {
                    0
                } else {
                    6 - (((self.scene_x + 5) - cel_x).abs()).max(0)
                };

                self.draw_walk_cat(
                    display,
                    self.scene_x as i16,
                    BOT as i16,
                    CATC.into_storage(),
                    (self.frame_no / 6) % 2,
                    jump,
                );
            }

            if self.scene_acting && millis() > self.scene_act_until {
                self.scene_acting = false;
            } else if !self.scene_acting && self.scene_x >= pause_pt {
                self.scene_x += 1;
            }

            if self.scene_x > (PANEL_W + 14) as i32 {
                self.scene_event = false;
                self.next_scene_at = millis() + (18_000u32 + esp_random() % 22_000u32);
            }
        } else {
            if !self.night_flutter_on && millis() > self.next_night_flutter_at {
                self.night_flutter_on = true;
                self.night_flutter_x = -6;
            }

            if self.night_flutter_on {
                let idx = ((self.frame_no >> 1) & 31) as usize;
                let flutter_y = TOP as i16 + 6 + WAVE_LUT[idx];
                self.draw_flutter(
                    display,
                    self.night_flutter_x,
                    flutter_y,
                    self.frame_no,
                    night,
                );
                self.night_flutter_x += 1;

                if self.night_flutter_x > (PANEL_W + 6) as i16 {
                    self.night_flutter_on = false;
                    self.next_night_flutter_at = millis() + 30_000u32 + esp_random() % 40_000u32;
                }
            }
        }
    }

    pub fn render(&mut self, display: &mut Display, hour: u8, min: u8, sec: u8, wday: u8) {
        let _ = display.clear(Rgb565::BLACK);

        let hv = if self.is_24h {
            hour
        } else {
            let h = hour % 12;
            if h == 0 {
                12
            } else {
                h
            }
        };

        let mut hs = String::<4>::new();
        let mut ms = String::<4>::new();
        if self.is_24h {
            let _ = write!(hs, "{:02}", hv);
        } else {
            let _ = write!(hs, "{}", hv);
        }

        let _ = write!(ms, "{:02}", min);

        let hw = (hs.len() as i32) * 10;
        let colon_w = 5;
        let mw = 24;
        let xoff = ((PANEL_W as i32 - (hw + colon_w + mw)) / 2).max(0);
        let yoff = 2;

        let char_style = MonoTextStyle::new(TextSize::LargeX.font(), Rgb565::GREEN);
        let text_style = TextStyleBuilder::new().baseline(Baseline::Top).build();

        // Hour and minutes
        let _ = Text::with_text_style(&hs, Point::new(xoff, yoff), char_style, text_style)
            .draw(display);
        let _ = Text::with_text_style(
            &ms,
            Point::new(xoff + hw + colon_w, yoff),
            char_style,
            text_style,
        )
        .draw(display);

        let colon_color = if sec % 2 == 1 {
            Rgb565::GREEN
        } else {
            Rgb565::new(0, 18, 0)
        };
        let colon_style = PrimitiveStyle::with_fill(colon_color);
        let cx = xoff + hw + 2;
        let _ = Rectangle::new(Point::new(cx, yoff + 5), Size::new(2, 2))
            .into_styled(colon_style)
            .draw(display);
        let _ = Rectangle::new(Point::new(cx, yoff + 13), Size::new(2, 2))
            .into_styled(colon_style)
            .draw(display);

        // Seconds
        let comet_y = yoff + 18;
        if sec > 0 {
            let trail_color = Rgb565::new(13, 13, 10);
            let _ = Line::new(Point::new(2, comet_y), Point::new(2 + sec as i32, comet_y))
                .into_styled(PrimitiveStyle::with_stroke(trail_color, 1))
                .draw(display);
        }

        let head_color = if (self.frame_no / 3) % 2 == 1 {
            Rgb565::CYAN
        } else {
            Rgb565::WHITE
        };
        let _ = Pixel(Point::new(2 + sec as i32, comet_y), head_color).draw(display);
        self.draw_ambient(display, hour, min, sec);
        textdraw::draw_text(
            display,
            2,
            47,
            tk(TextKey::PanelDow(wday)),
            TextSize::Small,
            C_DATE,
        );
        self.frame_no = self.frame_no.wrapping_add(1);
    }
}
