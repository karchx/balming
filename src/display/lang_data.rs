#[derive(Clone, Copy)]
pub enum TextKey {
    PanellHello,
    PanelDow(u8),
}

pub const fn tk(key: TextKey) -> &'static str {
    const DOW: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    match key {
        TextKey::PanellHello => "HELLO",
        TextKey::PanelDow(d) => DOW[(d % 7) as usize],
    }
}
