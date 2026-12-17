use macroquad::prelude::*;

pub fn draw_seven_seg_char(
    ch: char,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    thickness: f32,
    on_color: Color,
    off_color: Color,
) {
    let mask: u8 = match ch.to_ascii_uppercase() {
        '0' => 0b1111110,
        '1' => 0b0110000,
        '2' => 0b1101101,
        '3' => 0b1111001,
        '4' => 0b0110011,
        '5' => 0b1011011,
        '6' => 0b1011111,
        '7' => 0b1110000,
        '8' => 0b1111111,
        '9' => 0b1111011,
        '-' => 0b0000001,
        'A' => 0b1110111,
        'F' => 0b1000111,
        'R' => 0b0000101,
        'N' => 0b0010101,
        _ => 0b0000000,
    };

    let seg_on = |bit: u8| -> Color {
        if (mask & (1 << (6 - bit))) != 0 {
            on_color
        } else {
            off_color
        }
    };

    let t = thickness.max(1.5);
    let half_t = t * 0.5;
    let mid_y = y + h * 0.5;
    let bot_y = y + h;
    let right_x = x + w;

    draw_line(x + half_t, y + half_t, right_x - half_t, y + half_t, t, seg_on(0));
    draw_line(right_x - half_t, y + t, right_x - half_t, mid_y - half_t, t, seg_on(1));
    draw_line(right_x - half_t, mid_y + half_t, right_x - half_t, bot_y - t, t, seg_on(2));
    draw_line(x + half_t, bot_y - half_t, right_x - half_t, bot_y - half_t, t, seg_on(3));
    draw_line(x + half_t, mid_y + half_t, x + half_t, bot_y - t, t, seg_on(4));
    draw_line(x + half_t, y + t, x + half_t, mid_y - half_t, t, seg_on(5));
    draw_line(x + half_t, mid_y, right_x - half_t, mid_y, t, seg_on(6));
}

pub fn draw_seven_seg_text(
    text: &str,
    x: f32,
    y: f32,
    digit_w: f32,
    digit_h: f32,
    spacing: f32,
    thickness: f32,
    on_color: Color,
    off_color: Color,
) -> f32 {
    let mut cursor_x = x;
    let mut prev_was_digit = false;

    for ch in text.chars() {
        if ch == '.' {
            draw_circle(
                cursor_x + spacing * 0.22,
                y + digit_h - thickness * 0.5,
                thickness * 0.65,
                on_color,
            );
            cursor_x += spacing * 0.45;
            prev_was_digit = false;
            continue;
        }

        if prev_was_digit {
            cursor_x += spacing;
        }
        draw_seven_seg_char(ch, cursor_x, y, digit_w, digit_h, thickness, on_color, off_color);
        cursor_x += digit_w;
        prev_was_digit = true;
    }

    cursor_x - x
}

pub fn draw_recessed_led_panel(
    pos: Vec2,
    size: Vec2,
    label: &str,
    value: &str,
    unit: &str,
    active_color: Color,
    ghost_color: Color,
    scale: f32,
) {
    draw_rectangle(pos.x, pos.y, size.x, size.y, Color::from_rgba(7, 7, 9, 255));
    draw_rectangle_lines(
        pos.x,
        pos.y,
        size.x,
        size.y,
        2.0 * scale,
        Color::from_rgba(58, 58, 66, 255),
    );
    draw_line(
        pos.x + 2.0 * scale,
        pos.y + 3.0 * scale,
        pos.x + size.x - 2.0 * scale,
        pos.y + 3.0 * scale,
        3.0 * scale,
        Color::from_rgba(0, 0, 0, 160),
    );

    draw_text(
        label,
        pos.x + 10.0 * scale,
        pos.y + 15.0 * scale,
        14.0 * scale,
        Color::from_rgba(215, 195, 170, 245),
    );

    let seg_h = 22.0 * scale;
    let seg_w = 11.0 * scale;
    let seg_gap = 4.0 * scale;
    let seg_x = pos.x + 12.0 * scale;
    let seg_y = pos.y + 22.0 * scale;

    let advance = draw_seven_seg_text(
        value,
        seg_x,
        seg_y,
        seg_w,
        seg_h,
        seg_gap,
        2.5 * scale,
        active_color,
        ghost_color,
    );

    if !unit.is_empty() {
        let badge_x = seg_x + advance + 8.0 * scale;
        let badge_w = 34.0 * scale;
        let badge_h = 18.0 * scale;
        let badge_y = seg_y + seg_h - badge_h - 1.0 * scale;
        draw_rectangle(badge_x, badge_y, badge_w, badge_h, Color::from_rgba(24, 24, 28, 255));
        draw_rectangle_lines(badge_x, badge_y, badge_w, badge_h, 1.0 * scale, Color::from_rgba(80, 72, 62, 255));
        draw_text(
            unit,
            badge_x + 5.0 * scale,
            badge_y + 13.0 * scale,
            12.0 * scale,
            Color::from_rgba(235, 195, 140, 255),
        );
    }
}
