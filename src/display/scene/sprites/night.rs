use crate::display::scene::sprites::{NightSprites, Sprite, SpriteRenderer};
use crate::display::Display;

impl SpriteRenderer for NightSprites {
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
            Sprite::Frog => (),
            Sprite::Ghost => sprite.spr_ghost(display, x, y, frame, acting),
            Sprite::Bat => sprite.spr_bat(display, x, y, frame),
            Sprite::Bird => (),
        }
    }
}
