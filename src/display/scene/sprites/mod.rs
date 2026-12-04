use crate::display::{color565, Display};
use embedded_graphics::prelude::*;

pub mod day;
pub mod night;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sprite {
    Frog = 0,
    Ghost,
    Bat,
    Bird,
}

pub trait SpriteRenderer {
    fn draw(&self, sprite: Sprite, display: &mut Display, x: i16, y: i16, frame: u32, acting: bool);
}

pub struct DaySprites;
pub struct NightSprites;

impl Sprite {
    pub const DAY: [Sprite; 3] = [Sprite::Frog, Sprite::Ghost, Sprite::Bird];
    pub const NIGHT: [Sprite; 2] = [Sprite::Ghost, Sprite::Bat];

    pub const BY_LUT: [i8; 16] = [0, 1, 1, 2, 2, 2, 1, 1, 0, -1, -1, -2, -2, -2, -1, -1];

    pub fn random(rng: impl FnMut() -> u32, is_day: bool) -> Option<Self> {
        let mut rng = rng;
        let value = rng();
        if value % 2 == 0 {
            None
        } else {
            if is_day {
                let idx = ((value >> 1) as usize) % Self::DAY.len();
                Some(Self::DAY[idx])
            } else {
                let idx = ((value >> 1) as usize) % Self::NIGHT.len();
                Some(Self::NIGHT[idx])
            }
        }
    }

    pub fn spr_frog(self, display: &mut Display, x: i16, y: i16, frame: u32, acting: bool) {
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

    pub fn spr_ghost(self, display: &mut Display, x: i16, y: i16, frame: u32, acting: bool) {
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

    pub fn spr_bat(self, display: &mut Display, x: i16, y: i16, frame: u32) {
        let body = color565(95, 70, 125).into_storage();
        let wing = color565(65, 50, 90).into_storage();

        let idx = (frame & 15) as usize;
        let by: i16 = y + Self::BY_LUT[idx] as i16;
        let up = (frame & 2) != 0; // also = (f / 2) % 2;

        let (inner_dy, outer_dy) = if up { (-1, 0) } else { (0, -1) };

        display.draw_pixel(x, by, body);

        for side in [-1_i16, 1_i16] {
            display.draw_pixel(x + side, by + inner_dy, wing);
            display.draw_pixel(x + side * 2, by + outer_dy, wing);
        }
    }

    pub fn spr_bird(self, display: &mut Display, x: i16, y: i16, frame: u32) {
        let body = color565(220, 180, 60).into_storage();
        let wing = color565(255, 235, 150).into_storage();
        let beak = color565(240, 110, 40).into_storage();

        let idx = (frame & 15) as usize;
        let by = y + Self::BY_LUT[idx] as i16;
        let up = ((frame / 3) % 2) != 0;

        display.draw_pixel(x, by, body);
        display.draw_pixel(x + 1, by, beak);

        let wing_y = if up { by - 1 } else { by };
        for side in [-1_i16, 1_i16] {
            display.draw_pixel(x + side, wing_y, wing);
        }
    }
}
