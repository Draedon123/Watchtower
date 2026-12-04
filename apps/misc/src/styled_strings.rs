use std::fmt::Display;

#[macro_export]
macro_rules! println_styled {
  ($($methods: ident).+, $($arg:tt)*) => {
    println!("{}", format!($($arg)*).styled()$(.$methods())+)
  };
}

#[macro_export]
macro_rules! eprintln_styled {
  ($($methods: ident).+, $($arg:tt)*) => {
    eprintln!("{}", format!($($arg)*).styled()$(.$methods())+)
  };
}

#[derive(Debug)]
pub struct StyledString {
  raw: String,
  fg: Option<Colour>,
  bg: Option<Colour>,
}

impl StyledString {
  pub fn new(raw: String) -> Self {
    Self {
      raw,
      fg: Default::default(),
      bg: Default::default(),
    }
  }

  fn set_fg(&mut self, base_colour: BaseColour) -> &mut Self {
    match self.fg.as_mut() {
      Some(fg) => {
        fg.base = base_colour;
      }
      None => {
        self.fg = Some(Colour {
          base: base_colour,
          bright: false,
        });
      }
    };

    self
  }

  fn set_bg(&mut self, base_colour: BaseColour) -> &mut Self {
    match self.bg.as_mut() {
      Some(bg) => {
        bg.base = base_colour;
      }
      None => {
        self.bg = Some(Colour {
          base: base_colour,
          bright: false,
        });
      }
    };

    self
  }

  fn set_fg_brightness(&mut self, bright: bool) -> &mut Self {
    match self.fg.as_mut() {
      Some(fg) => {
        fg.bright = bright;
      }
      None => {
        self.fg = Some(Colour {
          base: BaseColour::Default,
          bright,
        });
      }
    };

    self
  }

  fn set_bg_brightness(&mut self, bright: bool) -> &mut Self {
    match self.bg.as_mut() {
      Some(bg) => {
        bg.bright = bright;
      }
      None => {
        self.bg = Some(Colour {
          base: BaseColour::Default,
          bright,
        });
      }
    };

    self
  }

  pub fn fg_black(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Black)
  }

  pub fn rg_red(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Red)
  }

  pub fn fg_green(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Green)
  }

  pub fn fg_yellow(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Yellow)
  }

  pub fn fg_blue(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Blue)
  }

  pub fn fg_magenta(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Magenta)
  }

  pub fn fg_cyan(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Cyan)
  }

  pub fn fg_white(&mut self) -> &mut Self {
    self.set_fg(BaseColour::White)
  }

  pub fn bg_black(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Black)
  }

  pub fn bg_red(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Red)
  }

  pub fn bg_green(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Green)
  }

  pub fn bg_yellow(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Yellow)
  }

  pub fn bg_blue(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Blue)
  }

  pub fn bg_magenta(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Magenta)
  }

  pub fn bg_cyan(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Cyan)
  }

  pub fn bg_white(&mut self) -> &mut Self {
    self.set_bg(BaseColour::White)
  }

  pub fn fg_bright(&mut self) -> &mut Self {
    self.set_fg_brightness(true)
  }

  pub fn bg_bright(&mut self) -> &mut Self {
    self.set_bg_brightness(true)
  }

  pub fn fg_dim(&mut self) -> &mut Self {
    self.set_fg_brightness(false)
  }

  pub fn bg_dim(&mut self) -> &mut Self {
    self.set_bg_brightness(false)
  }
}

impl Display for StyledString {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self.fg.as_ref() {
      Some(fg) => match self.bg.as_ref() {
        Some(bg) => {
          write!(
            f,
            "\x1b[{}m\x1b[{}m{}\x1b[{}m",
            fg.as_ansi(false),
            bg.as_ansi(true),
            self.raw,
            BaseColour::reset_ansi()
          )
        }
        None => {
          write!(
            f,
            "\x1b[{}m{}\x1b[{}m",
            fg.as_ansi(false),
            self.raw,
            BaseColour::reset_ansi()
          )
        }
      },
      None => match self.bg.as_ref() {
        Some(bg) => {
          write!(
            f,
            "\x1b[{}m{}\x1b[{}m",
            bg.as_ansi(true),
            self.raw,
            BaseColour::reset_ansi()
          )
        }
        None => {
          write!(f, "{}", self.raw)
        }
      },
    }
  }
}

impl From<String> for StyledString {
  fn from(value: String) -> Self {
    Self::new(value)
  }
}

impl From<&str> for StyledString {
  fn from(value: &str) -> Self {
    Self::new(value.to_owned())
  }
}

pub trait IntoStyled {
  fn styled(self) -> StyledString;
}

impl IntoStyled for String {
  fn styled(self) -> StyledString {
    StyledString::from(self)
  }
}

impl IntoStyled for &str {
  fn styled(self) -> StyledString {
    StyledString::from(self)
  }
}

#[derive(Debug, Default)]
pub struct Colour {
  base: BaseColour,
  bright: bool,
}

impl Colour {
  pub fn as_ansi(&self, bg: bool) -> String {
    if bg {
      if self.bright {
        self.base.as_ansi_bg_bright()
      } else {
        self.base.as_ansi_bg_normal()
      }
    } else {
      if self.bright {
        self.base.as_ansi_fg_bright()
      } else {
        self.base.as_ansi_fg_normal()
      }
    }
  }
}

#[derive(Debug, Default)]
pub enum BaseColour {
  Black,
  Red,
  Green,
  Yellow,
  Blue,
  Magenta,
  Cyan,
  White,
  #[default]
  Default,
}

impl BaseColour {
  fn as_ansi_fg_normal(&self) -> String {
    match self {
      Self::Black => "30",
      Self::Red => "31",
      Self::Green => "32",
      Self::Yellow => "33",
      Self::Blue => "34",
      Self::Magenta => "35",
      Self::Cyan => "36",
      Self::White => "37",
      Self::Default => "39",
    }
    .to_owned()
  }

  fn as_ansi_bg_normal(&self) -> String {
    match self {
      Self::Black => "40",
      Self::Red => "41",
      Self::Green => "42",
      Self::Yellow => "43",
      Self::Blue => "44",
      Self::Magenta => "45",
      Self::Cyan => "46",
      Self::White => "47",
      Self::Default => "49",
    }
    .to_owned()
  }

  fn as_ansi_fg_bright(&self) -> String {
    match self {
      Self::Black => "90",
      Self::Red => "91",
      Self::Green => "92",
      Self::Yellow => "93",
      Self::Blue => "94",
      Self::Magenta => "95",
      Self::Cyan => "96",
      Self::White => "97",
      Self::Default => "99",
    }
    .to_owned()
  }

  fn as_ansi_bg_bright(&self) -> String {
    match self {
      Self::Black => "100",
      Self::Red => "101",
      Self::Green => "102",
      Self::Yellow => "103",
      Self::Blue => "104",
      Self::Magenta => "105",
      Self::Cyan => "106",
      Self::White => "107",
      Self::Default => "109",
    }
    .to_owned()
  }

  fn reset_ansi() -> String {
    String::from("0")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  macro_rules! format_print {
    ($($arg:tt)*) => {
      {
        println!($($arg)*);
        format!($($arg)*)
      }
    };
  }

  #[test]
  fn test_fg_normal() {
    println!();
    assert_eq!(
      format_print!("{}", "Black fg normal".styled().fg_black()),
      "\x1b[30mBlack fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Red fg normal".styled().rg_red()),
      "\x1b[31mRed fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Green fg normal".styled().fg_green()),
      "\x1b[32mGreen fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Yellow fg normal".styled().fg_yellow()),
      "\x1b[33mYellow fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Blue fg normal".styled().fg_blue()),
      "\x1b[34mBlue fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Magenta fg normal".styled().fg_magenta()),
      "\x1b[35mMagenta fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Cyan fg normal".styled().fg_cyan()),
      "\x1b[36mCyan fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "White fg normal".styled().fg_white()),
      "\x1b[37mWhite fg normal\x1b[0m"
    );
  }

  #[test]
  fn test_bg_normal() {
    println!();
    assert_eq!(
      format_print!("{}", "Black bg normal".styled().bg_black()),
      "\x1b[40mBlack bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Red bg normal".styled().bg_red()),
      "\x1b[41mRed bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Green bg normal".styled().bg_green()),
      "\x1b[42mGreen bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Yellow bg normal".styled().bg_yellow()),
      "\x1b[43mYellow bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Blue bg normal".styled().bg_blue()),
      "\x1b[44mBlue bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Magenta bg normal".styled().bg_magenta()),
      "\x1b[45mMagenta bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Cyan bg normal".styled().bg_cyan()),
      "\x1b[46mCyan bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "White bg normal".styled().bg_white()),
      "\x1b[47mWhite bg normal\x1b[0m"
    );
  }

  #[test]
  fn test_fg_bright() {
    println!();
    assert_eq!(
      format_print!("{}", "Black fg bright".styled().fg_black().fg_bright()),
      "\x1b[90mBlack fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Red fg bright".styled().rg_red().fg_bright()),
      "\x1b[91mRed fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Green fg bright".styled().fg_green().fg_bright()),
      "\x1b[92mGreen fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Yellow fg bright".styled().fg_yellow().fg_bright()),
      "\x1b[93mYellow fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Blue fg bright".styled().fg_blue().fg_bright()),
      "\x1b[94mBlue fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!(
        "{}",
        "Magenta fg bright".styled().fg_magenta().fg_bright()
      ),
      "\x1b[95mMagenta fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Cyan fg bright".styled().fg_cyan().fg_bright()),
      "\x1b[96mCyan fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "White fg bright".styled().fg_white().fg_bright()),
      "\x1b[97mWhite fg bright\x1b[0m"
    );
  }

  #[test]
  fn test_bg_bright() {
    println!();
    assert_eq!(
      format_print!("{}", "Black bg bright".styled().bg_black().bg_bright()),
      "\x1b[100mBlack bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Red bg bright".styled().bg_red().bg_bright()),
      "\x1b[101mRed bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Green bg bright".styled().bg_green().bg_bright()),
      "\x1b[102mGreen bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Yellow bg bright".styled().bg_yellow().bg_bright()),
      "\x1b[103mYellow bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Blue bg bright".styled().bg_blue().bg_bright()),
      "\x1b[104mBlue bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!(
        "{}",
        "Magenta bg bright".styled().bg_magenta().bg_bright()
      ),
      "\x1b[105mMagenta bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Cyan bg bright".styled().bg_cyan().bg_bright()),
      "\x1b[106mCyan bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "White bg bright".styled().bg_white().bg_bright()),
      "\x1b[107mWhite bg bright\x1b[0m"
    );
  }

  #[test]
  fn test_combination() {
    println!();
    assert_eq!(
      format_print!(
        "{}",
        "Black fg normal, red bg normal"
          .styled()
          .fg_black()
          .bg_red()
      ),
      "\x1b[30m\x1b[41mBlack fg normal, red bg normal\x1b[0m"
    );

    assert_eq!(
      format_print!(
        "{}",
        "Black fg bright, red bg normal"
          .styled()
          .fg_black()
          .fg_bright()
          .bg_red()
      ),
      "\x1b[90m\x1b[41mBlack fg bright, red bg normal\x1b[0m"
    );

    assert_eq!(
      format_print!(
        "{}",
        "Black fg normal, red bg bright"
          .styled()
          .fg_black()
          .bg_red()
          .bg_bright()
      ),
      "\x1b[30m\x1b[101mBlack fg normal, red bg bright\x1b[0m"
    );

    assert_eq!(
      format_print!(
        "{}",
        "Black fg bright, red bg bright"
          .styled()
          .fg_black()
          .fg_bright()
          .bg_red()
          .bg_bright()
      ),
      "\x1b[90m\x1b[101mBlack fg bright, red bg bright\x1b[0m"
    );
  }
}
