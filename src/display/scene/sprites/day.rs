use crate::display::scene::sprites::{DaySprites, Sprite, SpriteRenderer};
use crate::display::Display;

impl SpriteRenderer for DaySprites {
    fn draw(
        &self,
        sprite: Sprite,
        display: &mut Display,
        x: i16,
        y: i16,
        frame: u32,
        acting: bool,
    ) {
        match sprite {
            Sprite::Frog => sprite.spr_frog(display, x, y, frame, acting),
            Sprite::Ghost => sprite.spr_ghost(display, x, y, frame, acting),
            Sprite::Bird => sprite.spr_bird(display, x, y, frame),
            Sprite::Bat => (),
        }
    }
}
