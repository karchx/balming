#[repr(C)]
pub struct Hub75Config {
    pub r1: i8,
    pub g1: i8,
    pub b1: i8,
    pub r2: i8,
    pub g2: i8,
    pub b2: i8,
    pub a: i8,
    pub b: i8,
    pub c: i8,
    pub d: i8,
    pub e: i8,
    pub lat: i8,
    pub oe: i8,
    pub clk: i8,
    pub width: u16,
    pub height: u16,
    pub double_buff: bool,
    pub shift_driver: u8,
    pub latch_blanking: u8,
    pub clkphase: bool,
    pub color_depth: u8,
    pub i2s_hz: u32, // 10000000 (10 MHz)
    pub min_refresh_rate: u16,
}

unsafe extern "C" {
    pub fn begin(cfg: *const Hub75Config) -> bool;
    pub fn draw_pixel(x: i16, y: i16, color: u16);
    pub fn fill_screen(color: u16);
    pub fn fill_rect(x: i16, y: i16, w: i16, h: i16, color: u16);
    pub fn draw_fast_hline(x: i16, y: i16, w: i16, color: u16);
    pub fn draw_fast_vline(x: i16, y: i16, h: i16, color: u16);
    pub fn set_brightness8(brightness: u8);
    pub fn flip_dma_buffer();
    pub fn get_refresh_rate() -> i32;
}
