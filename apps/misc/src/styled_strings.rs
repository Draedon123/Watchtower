use std::fmt::Display;

#[macro_export]
macro_rules! println_styled {
  ($($methods: ident).+, $($arg:tt)*) => {
      println!(
          "{}",
          format!($($arg)*)
              .styled()
              $(.$methods())+
      )
  };
}

#[macro_export]
macro_rules! eprintln_styled {
  ($($methods: ident).+, $($arg:tt)*) => {
      eprintln!(
          "{}",
          format!($($arg)*)
              .styled()
              $(.$methods())+
      )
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

  pub fn black_fg(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Black)
  }

  pub fn red_fg(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Red)
  }

  pub fn green_fg(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Green)
  }

  pub fn yellow_fg(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Yellow)
  }

  pub fn blue_fg(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Blue)
  }

  pub fn magenta_fg(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Magenta)
  }

  pub fn cyan_fg(&mut self) -> &mut Self {
    self.set_fg(BaseColour::Cyan)
  }

  pub fn white_fg(&mut self) -> &mut Self {
    self.set_fg(BaseColour::White)
  }

  pub fn black_bg(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Black)
  }

  pub fn red_bg(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Red)
  }

  pub fn green_bg(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Green)
  }

  pub fn yellow_bg(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Yellow)
  }

  pub fn blue_bg(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Blue)
  }

  pub fn magenta_bg(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Magenta)
  }

  pub fn cyan_bg(&mut self) -> &mut Self {
    self.set_bg(BaseColour::Cyan)
  }

  pub fn white_bg(&mut self) -> &mut Self {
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
      Self::Black => String::from("30"),
      Self::Red => String::from("31"),
      Self::Green => String::from("32"),
      Self::Yellow => String::from("33"),
      Self::Blue => String::from("34"),
      Self::Magenta => String::from("35"),
      Self::Cyan => String::from("36"),
      Self::White => String::from("37"),
      Self::Default => String::from("39"),
    }
  }

  fn as_ansi_bg_normal(&self) -> String {
    match self {
      Self::Black => String::from("40"),
      Self::Red => String::from("41"),
      Self::Green => String::from("42"),
      Self::Yellow => String::from("43"),
      Self::Blue => String::from("44"),
      Self::Magenta => String::from("45"),
      Self::Cyan => String::from("46"),
      Self::White => String::from("47"),
      Self::Default => String::from("49"),
    }
  }

  fn as_ansi_fg_bright(&self) -> String {
    match self {
      Self::Black => String::from("90"),
      Self::Red => String::from("91"),
      Self::Green => String::from("92"),
      Self::Yellow => String::from("93"),
      Self::Blue => String::from("94"),
      Self::Magenta => String::from("95"),
      Self::Cyan => String::from("96"),
      Self::White => String::from("97"),
      Self::Default => String::from("99"),
    }
  }

  fn as_ansi_bg_bright(&self) -> String {
    match self {
      Self::Black => String::from("100"),
      Self::Red => String::from("101"),
      Self::Green => String::from("102"),
      Self::Yellow => String::from("103"),
      Self::Blue => String::from("104"),
      Self::Magenta => String::from("105"),
      Self::Cyan => String::from("106"),
      Self::White => String::from("107"),
      Self::Default => String::from("109"),
    }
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
      format_print!("{}", "Black fg normal".styled().black_fg()),
      "\x1b[30mBlack fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Red fg normal".styled().red_fg()),
      "\x1b[31mRed fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Green fg normal".styled().green_fg()),
      "\x1b[32mGreen fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Yellow fg normal".styled().yellow_fg()),
      "\x1b[33mYellow fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Blue fg normal".styled().blue_fg()),
      "\x1b[34mBlue fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Magenta fg normal".styled().magenta_fg()),
      "\x1b[35mMagenta fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Cyan fg normal".styled().cyan_fg()),
      "\x1b[36mCyan fg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "White fg normal".styled().white_fg()),
      "\x1b[37mWhite fg normal\x1b[0m"
    );
  }

  #[test]
  fn test_bg_normal() {
    println!();
    assert_eq!(
      format_print!("{}", "Black bg normal".styled().black_bg()),
      "\x1b[40mBlack bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Red bg normal".styled().red_bg()),
      "\x1b[41mRed bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Green bg normal".styled().green_bg()),
      "\x1b[42mGreen bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Yellow bg normal".styled().yellow_bg()),
      "\x1b[43mYellow bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Blue bg normal".styled().blue_bg()),
      "\x1b[44mBlue bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Magenta bg normal".styled().magenta_bg()),
      "\x1b[45mMagenta bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Cyan bg normal".styled().cyan_bg()),
      "\x1b[46mCyan bg normal\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "White bg normal".styled().white_bg()),
      "\x1b[47mWhite bg normal\x1b[0m"
    );
  }

  #[test]
  fn test_fg_bright() {
    println!();
    assert_eq!(
      format_print!("{}", "Black fg bright".styled().black_fg().fg_bright()),
      "\x1b[90mBlack fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Red fg bright".styled().red_fg().fg_bright()),
      "\x1b[91mRed fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Green fg bright".styled().green_fg().fg_bright()),
      "\x1b[92mGreen fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Yellow fg bright".styled().yellow_fg().fg_bright()),
      "\x1b[93mYellow fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Blue fg bright".styled().blue_fg().fg_bright()),
      "\x1b[94mBlue fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!(
        "{}",
        "Magenta fg bright".styled().magenta_fg().fg_bright()
      ),
      "\x1b[95mMagenta fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Cyan fg bright".styled().cyan_fg().fg_bright()),
      "\x1b[96mCyan fg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "White fg bright".styled().white_fg().fg_bright()),
      "\x1b[97mWhite fg bright\x1b[0m"
    );
  }

  #[test]
  fn test_bg_bright() {
    println!();
    assert_eq!(
      format_print!("{}", "Black bg bright".styled().black_bg().bg_bright()),
      "\x1b[100mBlack bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Red bg bright".styled().red_bg().bg_bright()),
      "\x1b[101mRed bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Green bg bright".styled().green_bg().bg_bright()),
      "\x1b[102mGreen bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Yellow bg bright".styled().yellow_bg().bg_bright()),
      "\x1b[103mYellow bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Blue bg bright".styled().blue_bg().bg_bright()),
      "\x1b[104mBlue bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!(
        "{}",
        "Magenta bg bright".styled().magenta_bg().bg_bright()
      ),
      "\x1b[105mMagenta bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "Cyan bg bright".styled().cyan_bg().bg_bright()),
      "\x1b[106mCyan bg bright\x1b[0m"
    );
    assert_eq!(
      format_print!("{}", "White bg bright".styled().white_bg().bg_bright()),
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
          .black_fg()
          .red_bg()
      ),
      "\x1b[30m\x1b[41mBlack fg normal, red bg normal\x1b[0m"
    );

    assert_eq!(
      format_print!(
        "{}",
        "Black fg bright, red bg normal"
          .styled()
          .black_fg()
          .fg_bright()
          .red_bg()
      ),
      "\x1b[90m\x1b[41mBlack fg bright, red bg normal\x1b[0m"
    );

    assert_eq!(
      format_print!(
        "{}",
        "Black fg normal, red bg bright"
          .styled()
          .black_fg()
          .red_bg()
          .bg_bright()
      ),
      "\x1b[30m\x1b[101mBlack fg normal, red bg bright\x1b[0m"
    );

    assert_eq!(
      format_print!(
        "{}",
        "Black fg bright, red bg bright"
          .styled()
          .black_fg()
          .fg_bright()
          .red_bg()
          .bg_bright()
      ),
      "\x1b[90m\x1b[101mBlack fg bright, red bg bright\x1b[0m"
    );
  }
}
