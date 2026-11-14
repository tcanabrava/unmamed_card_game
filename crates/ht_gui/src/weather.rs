//! What falls from the sky in each season.
use crate::prelude::*;

pub(crate) fn describe_weather(state: Res<UiState>, mut weather: ResMut<Weather>) {
    let (color, radius, speed, count) = match state.game.season().id.as_str() {
        "winter" => (Color::srgba(1.0, 1.0, 1.0, 0.8), 2.5, 40.0, 160),
        "autumn" => (Color::srgba(0.95, 0.55, 0.15, 0.7), 3.5, 35.0, 60),
        "spring" => (Color::srgba(1.0, 0.70, 0.85, 0.7), 2.5, 25.0, 70),
        _ => (Color::srgba(1.0, 0.95, 0.6, 0.25), 1.5, 8.0, 40),
    };
    let style = WeatherStyle {
        color,
        radius,
        speed,
        count,
    };
    if weather.style != style || weather.top != TOP || weather.right != RIGHT {
        weather.style = style;
        weather.top = TOP;
        weather.right = RIGHT;
    }
}
