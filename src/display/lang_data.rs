#[derive(Clone, Copy)]
pub enum TextKey {
    PanellHello,
    PanelDow(u8),
    TGMenu,
    TGEvHead,
    TGEvEmpty,
    TGEvHelp,
}

pub const fn tk(key: TextKey) -> &'static str {
    const DOW: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    match key {
        TextKey::PanellHello => "HELLO",
        TextKey::PanelDow(d) => DOW[(d % 7) as usize],
        TextKey::TGMenu => "⏰ DigiFrame — tap a button below, or type:\n/msg <text> — scroll for 10 min\n/pin <text> — scroll until ⏹ Stop\n/play <name>   /del <name>\n/brightness <1-255>   /orient 0|90|180|270\n/units c|f   /clock 12|24   /lang %s\n/event add MM-DD [birthday|custom] mensaje   /event del MM-DD\n/char every <min> (0=off)   /char del <name>\nGIF upload: http://digiframe.local",
        TextKey::TGEvHead => "Dias Especiales",
        TextKey::TGEvEmpty => "(todavia no hay)",
        TextKey::TGEvHelp => "Agregar: /event add MM-DD [birthday|custom] mensaje\nEliminar: /event del MM-DD"
    }
}
