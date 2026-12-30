//! The performance agent. For each click on an eye it measures the network, the rendering of Nexus and
//! of the Default Viewer.
//!
//! Rendering is the time spent handing shapes to the graphics card and drawing, taken in the same way
//! for both. Neither includes downloading or unpacking files: the Default Viewer does both in threads
//! of its own, which a page cannot tell apart. Times are in milliseconds on the page's clock.

use serde_json::{json, Value};

/// A viewer that has drawn nothing new for this long is finished.
const QUIET: f64 = 5000.0;
/// For this long after the pointer moved over the viewer or something was clicked, the Default Viewer
/// draws and creates shapes only to highlight.
const HIGHLIGHTING: f64 = 1500.0;

/// What Nexus has in its picture.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shown { pub files: usize, pub triangles: usize, pub annotations: usize }

#[derive(Debug, Clone, Default)]
struct Click {
    at: f64,
    nexus: Option<f64>,
    default_viewer: Option<f64>,
    nexus_rendering: f64,
    default_viewer_rendering: f64,
    /// When each request began and ended, and whether it was for JT files: their tickets or the files.
    requests: Vec<(f64, f64, bool)>,
    /// Nexus is still waiting for files.
    loading: bool,
    /// The user has done something else since, which can make the Default Viewer draw as well.
    over: bool,
}

#[derive(Default)]
pub struct PerformanceAgent {
    clicks: Vec<Click>,
    shown: Shown,
    /// Files belonging to the open eyes, whether or not Nexus can read them.
    requested: usize,
    /// The Default Viewer received shapes that it has not drawn yet.
    new_shapes: bool,
    /// Work since the last picture of each.
    nexus_work: f64,
    default_viewer_work: f64,
    touched: Option<f64>,
}

/// `hours:minutes:seconds:milliseconds`
pub fn clock(ms: f64) -> String {
    let ms = ms.max(0.0).round() as u64;
    format!("{:02}:{:02}:{:02}:{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

impl Click {
    /// Time during which at least one request was under way, until both pictures were complete.
    fn network(&self, only_files: bool) -> f64 {
        let end = if self.loading { f64::MAX } else { self.nexus.into_iter().chain(self.default_viewer).fold(self.at, f64::max) };
        let mut requests = self.requests.clone();
        requests.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut total, mut covered) = (0.0, self.at);
        for (from, to, _) in requests.into_iter().filter(|r| r.2 || !only_files) {
            let (from, to) = (from.max(covered), to.min(end));
            if to > from { total += to - from; covered = to; }
        }
        total
    }
}

impl PerformanceAgent {
    pub fn eye_clicked(&mut self, now: f64) {
        self.new_shapes = false;
        (self.nexus_work, self.default_viewer_work) = (0.0, 0.0);
        self.clicks.push(Click { at: now, ..Click::default() });
    }

    /// The pointer moved over the viewer.
    pub fn touched(&mut self, now: f64) { self.touched = Some(now); }

    fn highlighting(&self, now: f64) -> bool { self.touched.is_some_and(|t| now - t < HIGHLIGHTING) }

    pub fn other_click(&mut self, now: f64) { self.touched(now); if let Some(c) = self.clicks.last_mut() { c.over = true; } }

    /// A request of the page, or a download of Nexus, is complete.
    pub fn requested(&mut self, from: f64, to: f64, for_files: bool) {
        if let Some(c) = self.clicks.last_mut().filter(|c| to > c.at && (c.loading || !c.over)) { c.requests.push((from, to, for_files)); }
    }

    pub fn nexus_worked(&mut self, ms: f64) { self.nexus_work += ms; }
    pub fn default_viewer_worked(&mut self, ms: f64) { self.default_viewer_work += ms; }

    pub fn default_viewer_received(&mut self, now: f64) { self.new_shapes |= !self.highlighting(now); }

    /// Answers whether the times have changed.
    pub fn default_viewer_drew(&mut self, now: f64) -> bool {
        let new_shapes = std::mem::take(&mut self.new_shapes);
        let work = std::mem::take(&mut self.default_viewer_work);
        let highlighting = self.highlighting(now);
        let Some(c) = self.clicks.last_mut() else { return false };
        let working = !c.over && c.default_viewer.is_none_or(|last| !highlighting && now - last < QUIET);
        if working || new_shapes { c.default_viewer = Some(now); c.default_viewer_rendering += work; }
        working || new_shapes
    }

    /// Only a picture with other contents counts, not one that was turned or highlighted.
    pub fn nexus_drew(&mut self, now: f64, shown: Shown, loading: usize, unreadable: usize) -> bool {
        self.requested = shown.files + loading + unreadable;
        let changed = std::mem::replace(&mut self.shown, shown) != shown;
        let work = std::mem::take(&mut self.nexus_work);
        let Some(c) = self.clicks.last_mut() else { return false };
        let working = c.loading || !c.over && c.nexus.is_none_or(|last| now - last < QUIET);
        c.loading = loading > 0;
        if changed && working { c.nexus = Some(now); c.nexus_rendering += work; }
        changed && working
    }

    /// Lines of text for the page; empty before the first click.
    pub fn report(&self) -> Value {
        let Some(last) = self.clicks.last() else { return json!([]) };
        let work = |end: Option<f64>, ms: f64| match end {
            None => "nothing new drawn".to_owned(),
            Some(_) if ms < 1.0 => format!("under {}", clock(1.0)),
            Some(_) => clock(ms),
        };
        json!([
            format!("Default Viewer rendering: {} / Nexus rendering: {}", work(last.default_viewer, last.default_viewer_rendering), work(last.nexus, last.nexus_rendering)),
            format!("Files requested by Default Viewer: {} · Request time (tickets + download): {}", self.requested, clock(last.network(true))),
            format!("Total network time (server): {}{}", clock(last.network(false)), if last.loading { ", still loading" } else { "" }),
        ])    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(files: usize) -> Shown { Shown { files, triangles: files * 10, annotations: 0 } }
    fn line(p: &PerformanceAgent, i: usize) -> String { p.report()[i].as_str().unwrap_or_default().to_owned() }

    fn ends(p: &PerformanceAgent) -> (Option<f64>, Option<f64>) { p.clicks.last().map(|c| (c.nexus, c.default_viewer)).unwrap_or_default() }

    #[test] fn time_runs_from_the_click_to_the_last_new_picture_of_each_viewer() {
        let mut p = PerformanceAgent::default();
        assert!(!p.default_viewer_drew(10.0), "nothing is measured before a click");
        p.eye_clicked(1000.0);
        p.default_viewer_drew(1500.0);
        p.nexus_drew(2000.0, shown(1), 3, 0);
        // A slow download: Nexus knows that it is not finished, the Default Viewer has new shapes.
        p.nexus_drew(9000.0, shown(3), 0, 1);
        p.default_viewer_received(8240.0);
        p.default_viewer_drew(8250.0);
        assert_eq!(ends(&p), (Some(9000.0), Some(8250.0)));
    }

    #[test] fn rendering_is_only_the_work_for_new_pictures() {
        let mut p = PerformanceAgent::default();
        p.default_viewer_worked(500.0);
        p.nexus_worked(500.0);
        p.eye_clicked(0.0);
        for (at, files) in [(1000.0, 1), (2000.0, 2)] {
            p.nexus_worked(4.0);
            p.nexus_worked(3.0);
            p.nexus_drew(at, shown(files), 0, 0);
            p.default_viewer_worked(20.0);
            p.default_viewer_drew(at + 5.0);
        }
        // Turning the model.
        p.other_click(3000.0);
        p.nexus_worked(5.0);
        p.nexus_drew(3010.0, shown(2), 0, 0);
        p.default_viewer_worked(5.0);
        p.default_viewer_drew(3010.0);
        assert_eq!(line(&p, 0), "Default Viewer rendering: 00:00:00:040 / Nexus rendering: 00:00:00:014");
        p.eye_clicked(9000.0);
        p.nexus_worked(0.3);
        p.nexus_drew(9020.0, shown(0), 0, 0);
        assert_eq!(line(&p, 0), "Default Viewer rendering: nothing new drawn / Nexus rendering: under 00:00:00:001");
        assert_eq!(clock(3_723_004.0), "01:02:03:004");
    }

    #[test] fn network_counts_simultaneous_requests_once_and_ends_with_the_picture() {
        let mut p = PerformanceAgent::default();
        p.eye_clicked(1000.0);
        p.nexus_drew(1100.0, shown(1), 1, 0);
        for (from, to, files) in [(1500.0, 1700.0, true), (100.0, 900.0, true), (900.0, 1200.0, false), (1600.0, 1800.0, true), (1550.0, 1600.0, false), (2900.0, 3500.0, false)] { p.requested(from, to, files); }
        p.nexus_drew(3000.0, shown(2), 0, 0);
        assert_eq!(line(&p, 1), "Files requested by Default Viewer: 2 · Request time (tickets + download): 00:00:00:300");
        assert_eq!(line(&p, 2), "Total network time (server): 00:00:00:600");
    }

    #[test] fn turning_selecting_and_later_redraws_do_not_count() {
        let mut p = PerformanceAgent::default();
        p.eye_clicked(0.0);
        p.nexus_drew(100.0, shown(2), 0, 0);
        p.default_viewer_drew(200.0);
        assert!(!p.nexus_drew(300.0, shown(2), 0, 0));
        assert!(!p.default_viewer_drew(6000.0));
        p.other_click(390.0);
        assert!(!p.default_viewer_drew(400.0) && !p.nexus_drew(500.0, shown(1), 0, 0));
        assert_eq!(ends(&p), (Some(100.0), Some(200.0)));
    }

    #[test] fn highlighting_in_the_default_viewer_does_not_count() {
        let mut p = PerformanceAgent::default();
        p.eye_clicked(0.0);
        p.default_viewer_drew(2500.0);
        for at in [3000.0, 38_900.0] {
            p.touched(at);
            p.default_viewer_received(at + 10.0);
            assert!(!p.default_viewer_drew(at + 14.0));
        }
        assert_eq!(ends(&p), (None, Some(2500.0)));
    }
}
