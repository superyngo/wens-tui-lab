//! Progress bar and spinner (`progress-spinner.md`). A job shows a spinner while its size is
//! unknown and a `Gauge` once it is known — never a bar that pretends to know. Animation
//! frames come from the tick count in state, so rendering stays pure (`ui.pure-render`).

use crate::geom::text_width;

/// Braille spinner, one cell wide.
pub const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// Ticks (100 ms) spent with an unknown size before the demo job learns its total.
pub const PREPARE_TICKS: u32 = 10;
pub const TOTAL: u32 = 40;
/// Narrower than this, the gauge drops its percentage label and keeps the bar.
pub const LABEL_MIN_WIDTH: u16 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JobState {
    #[default]
    Idle,
    Running,
    Paused,
    Done,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Job {
    pub state: JobState,
    /// Ticks spent running (paused time does not count).
    pub ticks: u32,
}

impl Job {
    /// Start (or restart from zero), pause, resume.
    pub fn toggle(&mut self) {
        self.state = match self.state {
            JobState::Running => JobState::Paused,
            JobState::Paused => JobState::Running,
            JobState::Idle | JobState::Done | JobState::Cancelled => {
                self.ticks = 0;
                JobState::Running
            }
        };
    }

    pub fn can_cancel(&self) -> bool {
        matches!(self.state, JobState::Running | JobState::Paused)
    }

    pub fn cancel(&mut self) {
        if self.can_cancel() {
            self.state = JobState::Cancelled;
        }
    }

    pub fn running(&self) -> bool {
        self.state == JobState::Running
    }

    /// Advance one tick; true exactly once, on the tick the job finishes.
    pub fn tick(&mut self) -> bool {
        if !self.running() {
            return false;
        }
        self.ticks += 1;
        if self.done() == Some(TOTAL) {
            self.state = JobState::Done;
            return true;
        }
        false
    }

    /// Steps done, once the total is known.
    pub fn done(&self) -> Option<u32> {
        (self.ticks >= PREPARE_TICKS).then(|| (self.ticks - PREPARE_TICKS).min(TOTAL))
    }

    pub fn ratio(&self) -> Option<f64> {
        self.done().map(|d| f64::from(d) / f64::from(TOTAL))
    }

    /// One-cell state glyph: the spinner while running, a still mark otherwise.
    pub fn glyph(&self) -> &'static str {
        match self.state {
            JobState::Running => FRAMES[self.ticks as usize % FRAMES.len()],
            JobState::Paused => "‖",
            JobState::Done => "✓",
            JobState::Cancelled => "×",
            JobState::Idle => "·",
        }
    }

    pub fn word(&self) -> &'static str {
        match self.state {
            JobState::Running if self.done().is_none() => "preparing",
            JobState::Running => "copying",
            JobState::Paused => "paused",
            JobState::Done => "done",
            JobState::Cancelled => "cancelled",
            JobState::Idle => "idle",
        }
    }

    /// The toggle's label for the state it is in.
    pub fn toggle_label(&self) -> &'static str {
        match self.state {
            JobState::Running => "pause",
            JobState::Paused => "resume",
            _ => "start",
        }
    }
}

/// Percentage label for a gauge `width` columns wide; `None` when it would crowd the bar.
pub fn gauge_label(ratio: f64, width: u16) -> Option<String> {
    let label = format!("{:.0}%", ratio * 100.0);
    (width >= LABEL_MIN_WIDTH.max(text_width(&label) + 2)).then_some(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_starts_pauses_resumes_and_restarts_from_zero() {
        let mut job = Job::default();
        job.toggle();
        assert_eq!(job.state, JobState::Running);
        job.tick();
        job.toggle();
        assert_eq!(job.state, JobState::Paused);
        job.toggle();
        assert_eq!((job.state, job.ticks), (JobState::Running, 1));
        job.cancel();
        job.toggle();
        assert_eq!((job.state, job.ticks), (JobState::Running, 0));
    }

    #[test]
    fn size_is_unknown_while_preparing_then_known() {
        let mut job = Job::default();
        job.toggle();
        for _ in 0..PREPARE_TICKS - 1 {
            job.tick();
        }
        assert_eq!(job.ratio(), None);
        assert_eq!(job.word(), "preparing");
        job.tick();
        assert_eq!(job.ratio(), Some(0.0));
        assert_eq!(job.word(), "copying");
    }

    #[test]
    fn finishing_reports_once_and_stops_ticking() {
        let mut job = Job::default();
        job.toggle();
        let finished: Vec<bool> = (0..PREPARE_TICKS + TOTAL + 5).map(|_| job.tick()).collect();
        assert_eq!(finished.iter().filter(|f| **f).count(), 1);
        assert_eq!(job.state, JobState::Done);
        assert_eq!(job.ratio(), Some(1.0));
    }

    #[test]
    fn paused_and_cancelled_jobs_do_not_advance_or_animate() {
        let mut job = Job::default();
        job.toggle();
        job.tick();
        job.toggle();
        let before = (job.ticks, job.glyph());
        job.tick();
        assert_eq!((job.ticks, job.glyph()), before);
        job.cancel();
        assert!(!job.can_cancel());
        job.tick();
        assert_eq!(job.glyph(), "×");
    }

    #[test]
    fn spinner_frames_cycle_one_per_tick() {
        let mut job = Job::default();
        job.toggle();
        let mut seen = vec![job.glyph()];
        for _ in 0..FRAMES.len() {
            job.tick();
            seen.push(job.glyph());
        }
        assert_eq!(&seen[..FRAMES.len()], &FRAMES[..]);
        assert_eq!(seen[FRAMES.len()], FRAMES[0]);
    }

    #[test]
    fn the_label_drops_before_the_bar_when_narrow() {
        assert_eq!(gauge_label(0.5, 40).as_deref(), Some("50%"));
        assert_eq!(gauge_label(1.0, LABEL_MIN_WIDTH).as_deref(), Some("100%"));
        assert_eq!(gauge_label(0.5, LABEL_MIN_WIDTH - 1), None);
    }
}
