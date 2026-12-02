use crate::model::Config;
use anyhow::{Context, Result};
use command_group::CommandGroup;
use std::{
    io::Read,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

// Drain both pipes even after the display limit so a noisy child cannot stall on a full pipe.
fn tail(mut stream: impl Read, limit: usize) -> std::io::Result<String> {
    let mut result = std::collections::VecDeque::new();
    let mut discarded = false;
    let mut chunk = [0u8; 4096];
    loop {
        let count = stream.read(&mut chunk)?;
        if count == 0 {
            break;
        }
        result.extend(&chunk[..count]);
        if result.len() > limit {
            result.drain(..result.len() - limit);
            discarded = true;
        }
    }
    let bytes: Vec<u8> = result.into();
    Ok(format!(
        "{}{}",
        if discarded { "[truncated]\n" } else { "" },
        String::from_utf8_lossy(&bytes)
    ))
}

pub fn capture(cmd: &mut Command, cfg: &Config) -> Result<(bool, String)> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .group_spawn()?;
    let out = child.inner().stdout.take().context("missing stdout")?;
    let err = child.inner().stderr.take().context("missing stderr")?;
    let limit = cfg.check_output_bytes;
    let stdout = thread::spawn(move || tail(out, limit / 2));
    let stderr = thread::spawn(move || tail(err, limit - limit / 2));
    let started = Instant::now();
    let mut status = None;
    loop {
        if status.is_none() {
            status = child.inner().try_wait()?;
        }
        if let Some(s) = status
            && stdout.is_finished()
            && stderr.is_finished()
        {
            let out = stdout
                .join()
                .map_err(|_| anyhow::anyhow!("stdout reader stopped"))??;
            let err = stderr
                .join()
                .map_err(|_| anyhow::anyhow!("stderr reader stopped"))??;
            return Ok((s.success(), format!("{s}\n{out}{err}")));
        }
        if started.elapsed() >= Duration::from_secs(cfg.check_timeout_secs) {
            if let Err(e) = child.kill()
                && status.is_none()
            {
                return Err(e.into());
            }
            if status.is_none() {
                child.inner().wait()?;
            }
            return Ok((
                false,
                format!("timed out after {}s", cfg.check_timeout_secs),
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
}
