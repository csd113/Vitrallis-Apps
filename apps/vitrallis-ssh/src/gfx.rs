use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
    render::{BlendMode, Canvas, Texture, TextureCreator},
    video::{Window, WindowContext},
};
use vt100::Color as VtColor;

pub const WIDTH: u32 = 480;
pub const HEIGHT: u32 = 272;
pub const BG: Color = Color::RGB(15, 25, 38);
pub const PANEL: Color = Color::RGB(24, 40, 55);
pub const SELECTED: Color = Color::RGB(25, 58, 60);
pub const LINE: Color = Color::RGB(49, 73, 89);
pub const INK: Color = Color::RGB(238, 248, 248);
pub const MUTED: Color = Color::RGB(167, 192, 203);
pub const MINT: Color = Color::RGB(104, 229, 193);
pub const WARN: Color = Color::RGB(255, 183, 157);
pub const TERM: Color = Color::RGB(8, 15, 24);

pub type DrawResult<T = ()> = Result<T, String>;

pub struct Font<'a> {
    atlas: Texture<'a>,
    data: &'static [u8],
    width: u32,
    height: u32,
}

impl<'a> Font<'a> {
    fn new(
        creator: &'a TextureCreator<WindowContext>,
        data: &'static [u8],
        width: u32,
        height: u32,
    ) -> DrawResult<Self> {
        let count = data.len() / (1 + (width * height / 2) as usize);
        let rows = u32::try_from(count.div_ceil(16)).map_err(|err| err.to_string())?;
        let mut atlas = creator
            .create_texture_static(PixelFormatEnum::RGBA32, width * 16, height * rows)
            .map_err(|err| err.to_string())?;
        let (w, h) = (width as usize, height as usize);
        let pitch = w * 16 * 4;
        let mut pixels = vec![255; pitch * h * rows as usize];
        for glyph in 0..count {
            for row in 0..h {
                for col in 0..w {
                    let sample = row * w + col;
                    let pair = data[glyph * (1 + w * h / 2) + 1 + sample / 2];
                    let alpha = if sample % 2 == 0 {
                        pair >> 4
                    } else {
                        pair & 0x0f
                    } * 17;
                    let index = (glyph / 16 * h + row) * pitch + (glyph % 16 * w + col) * 4 + 3;
                    pixels[index] = alpha;
                }
            }
        }
        atlas
            .update(None, &pixels, pitch)
            .map_err(|err| err.to_string())?;
        atlas.set_blend_mode(BlendMode::Blend);
        Ok(Self {
            atlas,
            data,
            width,
            height,
        })
    }

    fn item(&self, ch: char) -> u32 {
        if ch.is_ascii() && !ch.is_ascii_control() {
            u32::from(ch) - 32
        } else if self.width == 8 && ('\u{2500}'..='\u{257f}').contains(&ch) {
            95 + u32::from(ch) - 0x2500
        } else {
            31
        }
    }

    pub fn advance(&self, ch: char) -> i32 {
        let stride = 1 + (self.width * self.height / 2) as usize;
        i32::from(self.data[self.item(ch) as usize * stride])
    }

    pub fn measure(&self, text: &str) -> i32 {
        text.chars().map(|ch| self.advance(ch)).sum()
    }

    pub fn text(
        &mut self,
        canvas: &mut Canvas<Window>,
        x: i32,
        y: i32,
        text: &str,
        max: i32,
        color: Color,
    ) {
        let mut dx = 0;
        self.atlas.set_color_mod(color.r, color.g, color.b);
        for ch in text.chars() {
            let advance = self.advance(ch);
            if dx + advance > max {
                break;
            }
            if ch != ' ' {
                let id = self.item(ch);
                let src = Rect::new(
                    i32::try_from(id % 16 * self.width).unwrap_or(0),
                    i32::try_from(id / 16 * self.height).unwrap_or(0),
                    self.width,
                    self.height,
                );
                let dst = Rect::new(x + dx, y, self.width, self.height);
                let _ = canvas.copy(&self.atlas, src, dst);
            }
            dx += advance;
        }
    }
}

pub struct Fonts<'a> {
    pub body: Font<'a>,
    pub title: Font<'a>,
    pub term: Font<'a>,
}

impl<'a> Fonts<'a> {
    pub fn new(creator: &'a TextureCreator<WindowContext>) -> DrawResult<Self> {
        Ok(Self {
            body: Font::new(creator, include_bytes!("../assets/body.mask"), 18, 18)?,
            title: Font::new(creator, include_bytes!("../assets/title.mask"), 24, 25)?,
            term: Font::new(creator, include_bytes!("../assets/terminal.mask"), 8, 16)?,
        })
    }
}

pub fn fill(canvas: &mut Canvas<Window>, rect: Rect, color: Color) {
    canvas.set_draw_color(color);
    let _ = canvas.fill_rect(rect);
}

pub fn outline(canvas: &mut Canvas<Window>, rect: Rect, color: Color) {
    canvas.set_draw_color(color);
    let _ = canvas.draw_rect(rect);
}

fn term_color(color: VtColor, default: Color) -> Color {
    match color {
        VtColor::Default => default,
        VtColor::Rgb(r, g, b) => Color::RGB(r, g, b),
        VtColor::Idx(index) => {
            const ANSI: [(u8, u8, u8); 16] = [
                (12, 22, 32),
                (220, 91, 99),
                (124, 204, 134),
                (232, 183, 106),
                (130, 163, 234),
                (199, 139, 219),
                (109, 203, 211),
                (204, 217, 223),
                (110, 126, 139),
                (252, 124, 132),
                (155, 238, 164),
                (255, 216, 128),
                (158, 195, 255),
                (232, 168, 248),
                (149, 242, 243),
                (244, 250, 252),
            ];
            let (r, g, b) = match index {
                0..=15 => ANSI[usize::from(index)],
                16..=231 => {
                    let n = index - 16;
                    let levels = [0, 95, 135, 175, 215, 255];
                    (
                        levels[usize::from(n / 36)],
                        levels[usize::from(n / 6 % 6)],
                        levels[usize::from(n % 6)],
                    )
                }
                _ => {
                    let n = 8 + (index - 232) * 10;
                    (n, n, n)
                }
            };
            Color::RGB(r, g, b)
        }
    }
}

pub fn terminal(
    canvas: &mut Canvas<Window>,
    font: &mut Font<'_>,
    screen: &vt100::Screen,
    active: bool,
) {
    fill(canvas, Rect::new(0, 38, WIDTH, 234), TERM);
    let (rows, cols) = screen.size();
    for row in 0..rows {
        for col in 0..cols {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let x = 8 + i32::from(col) * 8;
            let y = 40 + i32::from(row) * 16;
            let mut fg = term_color(cell.fgcolor(), INK);
            let mut bg = term_color(cell.bgcolor(), TERM);
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
            }
            let wide = if cell.is_wide() { 16 } else { 8 };
            if bg != TERM {
                fill(canvas, Rect::new(x, y, wide, 16), bg);
            }
            if cell.has_contents() {
                let contents = cell.contents();
                font.text(canvas, x, y, contents, 8, fg);
                if cell.underline() {
                    fill(canvas, Rect::new(x, y + 14, wide, 1), fg);
                }
            }
        }
    }
    if active && !screen.hide_cursor() && screen.scrollback() == 0 {
        let (row, col) = screen.cursor_position();
        fill(
            canvas,
            Rect::new(8 + i32::from(col) * 8, 54 + i32::from(row) * 16, 8, 2),
            MINT,
        );
    }
}

pub fn logo(canvas: &mut Canvas<Window>, x: i32, y: i32) {
    fill(canvas, Rect::new(x, y, 30, 30), SELECTED);
    outline(canvas, Rect::new(x, y, 30, 30), LINE);
    canvas.set_draw_color(MINT);
    for offset in 0..2 {
        let _ = canvas.draw_line((x + 7, y + 9 + offset), (x + 14, y + 15 + offset));
        let _ = canvas.draw_line((x + 14, y + 15 + offset), (x + 7, y + 21 + offset));
    }
    fill(canvas, Rect::new(x + 17, y + 20, 7, 2), MINT);
}
