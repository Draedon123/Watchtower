use std::{error::Error, fmt::Display, fs::read_to_string};

use watchtower_server::data::DataEntry;

use crate::watchtower_bridge::Bridge;

pub const KEY: &str = "cpu_usage";

pub struct CpuUsage {
  last_total: u64,
  last_idle: u64,
}

impl CpuUsage {
  pub fn new() -> Self {
    let (total, idle) = Self::read_cpu_times().unwrap_or((0, 0));

    Self {
      last_total: total,
      last_idle: idle,
    }
  }

  pub fn get_usage(&mut self) -> Result<f32, CpuUsageError> {
    let (new_total, new_idle) = Self::read_cpu_times()?;

    let delta_total = new_total - self.last_total;
    let delta_idle = new_idle - self.last_idle;
    let delta_active = delta_total - delta_idle;

    let usage = (delta_active as f32) / (delta_total as f32);

    self.last_total = new_total;
    self.last_idle = new_idle;

    Ok(usage)
  }

  fn read_cpu_times() -> Result<(u64, u64), CpuUsageError> {
    let stats =
      read_to_string("/proc/stat").map_err(CpuUsageError::ReadError)?;
    let cpu_line = stats
      .lines()
      .find(|line| line.starts_with("cpu "))
      .ok_or(CpuUsageError::MalformedLine)?;
    let values: Vec<_> = cpu_line
      .split_whitespace()
      .skip(1)
      .map(|value| value.parse::<u64>().unwrap_or(0))
      .collect();

    let total_time = values.iter().take(8).sum();
    // idle and iowait
    let idle_time = values[3] + values[4];

    Ok((total_time, idle_time))
  }
}

impl Bridge for CpuUsage {
  fn get_data(&mut self) -> Result<DataEntry, Box<dyn Error>> {
    Ok(DataEntry::from(self.get_usage()?))
  }

  fn key(&self) -> &'static str {
    KEY
  }
}

impl Default for CpuUsage {
  fn default() -> Self {
    Self::new()
  }
}

#[derive(Debug)]
pub enum CpuUsageError {
  ReadError(std::io::Error),
  MalformedLine,
}

impl Error for CpuUsageError {}

impl Display for CpuUsageError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::ReadError(error) => error.fmt(f),
      Self::MalformedLine => write!(f, "Malformed /proc/stat output"),
    }
  }
}
