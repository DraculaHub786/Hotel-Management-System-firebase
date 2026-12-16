use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use qrcode::render::svg;
use qrcode::QrCode;

pub fn generate_qr_data_uri(payload: &str) -> String {
    match QrCode::new(payload.as_bytes()) {
        Ok(code) => {
            let svg_str = code
                .render::<svg::Color>()
                .min_dimensions(220, 220)
                .dark_color(svg::Color("#1B2A29"))
                .light_color(svg::Color("#FFFFFF"))
                .build();
            let b64 = B64.encode(svg_str.as_bytes());
            format!("data:image/svg+xml;base64,{b64}")
        }
        Err(_) => String::new(),
    }
}
