//! The scheduler is independent of the window, input driver and clock source.
use crate::model::*;
use std::collections::BTreeMap;
pub type Tick = u64;
#[derive(Default)]
struct Lane {
    index: usize,
    held: Option<u16>,
    interrupted: bool,
    due: Option<Tick>,
    base: Tick,
}
impl Lane {
    // Traverse waits identically on initial entry, between keys and at every wrap.
    // Only arm the timer once for a run of adjacent waits.
    fn skip_waits(&mut self, row: &Row, mut due: Tick) -> Tick {
        while let Some(wait) = row.steps.get(self.index).filter(|s| s.is_wait()) {
            due += u64::from(wait.ms);
            self.index += 1;
        }
        due
    }
    fn start_round(&mut self, row: &Row, base: Tick) {
        self.base = base;
        self.index = 0;
        self.due = Some(self.skip_waits(row, base));
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Output {
    Key(u16, bool),
    Move(CursorPoint),
}
struct Run {
    start: Tick,
    cursor: usize,
    lanes: Vec<Lane>,
}
impl Run {
    fn shift(&mut self, delta: Tick) {
        self.start += delta;
        for lane in &mut self.lanes {
            lane.base += delta;
            if let Some(due) = &mut lane.due {
                *due += delta;
            }
        }
    }
}
pub struct Engine {
    pub desk: Desk,
    runs: BTreeMap<usize, Run>,
    owners: [u16; INPUT_COUNT],
    pub focused: bool,
    physical: [bool; INPUT_COUNT],
    pub output: Vec<Output>,
}
impl Engine {
    pub fn new(desk: Desk) -> Self {
        Self {
            desk,
            runs: BTreeMap::new(),
            owners: [0; INPUT_COUNT],
            focused: false,
            physical: [false; INPUT_COUNT],
            output: Vec::with_capacity(32),
        }
    }
    pub fn active(&self) -> impl Iterator<Item = usize> + '_ {
        self.runs.keys().copied()
    }
    pub fn running(&self) -> bool {
        !self.runs.is_empty()
    }
    pub fn next(&self) -> Option<Tick> {
        if !self.focused {
            return None;
        }
        self.runs
            .iter()
            .filter_map(|(&i, run)| {
                let movement = self.desk.current().binds[i]
                    .motion()
                    .get(run.cursor)
                    .map(|p| run.start + u64::from(p.at));
                run.lanes.iter().filter_map(|l| l.due).chain(movement).min()
            })
            .min()
    }
    pub fn focus(&mut self, focused: bool) {
        self.stop();
        self.focused = focused;
        self.physical.fill(false)
    }
    // The driver releases its actual inputs on focus loss. Keep the timeline,
    // but never press an interrupted tap a second time when focus returns.
    pub fn suspend(&mut self) {
        self.focused = false;
        self.output.clear();
        for run in self.runs.values_mut() {
            for lane in &mut run.lanes {
                if lane.due.is_some()
                    && let Some(k) = lane.held.take()
                {
                    self.owners[k as usize] -= 1;
                    lane.interrupted = true;
                }
            }
        }
    }
    pub fn resume(&mut self, elapsed: Tick) {
        self.focused = true;
        for run in self.runs.values_mut() {
            run.shift(elapsed);
        }
        for (k, &count) in self.owners.iter().enumerate() {
            if count > 0 {
                self.output.push(Output::Key(k as u16, true));
            }
        }
    }
    pub fn edge(&mut self, k: u16, down: bool) -> bool {
        let before = std::mem::replace(&mut self.physical[k as usize], down);
        down && !before
    }
    pub fn trigger(&mut self, k: u16, now: Tick) {
        if k == self.desk.emergency {
            self.stop();
            return;
        }
        if !self.focused {
            return;
        }
        let Some((i, b)) = self
            .desk
            .current()
            .binds
            .iter()
            .enumerate()
            .find(|(_, b)| b.on && b.hot == k)
        else {
            return;
        };
        if self.runs.contains_key(&i) {
            if b.persistent() || b.moves_pointer() {
                self.cancel(i)
            }
            return;
        }
        // Two recordings must never compete for the one physical cursor.
        if b.moves_pointer()
            && let Some(previous) = self
                .runs
                .keys()
                .copied()
                .find(|&n| self.desk.current().binds[n].moves_pointer())
        {
            self.cancel(previous);
        }
        self.runs.insert(
            i,
            Run {
                start: now,
                cursor: 0,
                lanes: self.desk.current().binds[i]
                    .rows
                    .iter()
                    .map(|r| {
                        let mut lane = Lane::default();
                        lane.start_round(r, now);
                        lane
                    })
                    .collect(),
            },
        );
        self.advance(now)
    }
    fn cancel(&mut self, i: usize) {
        if let Some(run) = self.runs.remove(&i) {
            for lane in run.lanes {
                if let Some(k) = lane.held {
                    release(&mut self.owners, &mut self.output, k)
                }
            }
        }
    }
    pub fn stop(&mut self) {
        while let Some(&i) = self.runs.keys().next() {
            self.cancel(i)
        }
    }
    pub fn advance(&mut self, now: Tick) {
        if !self.focused {
            return;
        }
        let plan = self.desk.current();
        self.runs.retain(|i, run| {
            let binding = &plan.binds[*i];
            let points = binding.motion();
            // Late wakes may skip intermediate motion but must never move past
            // a button edge. Keep every lane on the same clock as the pointer.
            if run.cursor < points.len()
                && let Some(edge) = run.lanes.iter().filter_map(|lane| lane.due).min()
                && edge < now
            {
                run.shift(now - edge);
            }
            // Move before button edges due at this time. Skip stale samples after a late wake.
            let pending = &points[run.cursor..];
            let count = pending.partition_point(|p| run.start + u64::from(p.at) <= now);
            if count > 0 {
                self.output.push(Output::Move(pending[count - 1]));
                run.cursor += count;
            }
            let mut live = run.cursor < points.len();
            for (lane, r) in run.lanes.iter_mut().zip(&binding.rows) {
                // A late wake-up must not cause a burst of stale clicks. Preserve the next release.
                // Instant moves do not consume a tick. A full row plus the next
                // start is enough even if a repeating row wakes up very late.
                for _ in 0..r.steps.len() + 2 {
                    let Some(t) = lane.due else { break };
                    if t > now {
                        break;
                    }
                    // A one-shot sequence can end with a wait after the last release.
                    let Some(step) = r.steps.get(lane.index) else {
                        lane.due = None;
                        break;
                    };
                    debug_assert!(!step.is_wait());
                    if std::mem::take(&mut lane.interrupted) {
                        // Already released when the game lost focus.
                    } else if let Some(k) = lane.held.take() {
                        release(&mut self.owners, &mut self.output, k);
                    } else if let Some([x, y]) = step.target {
                        self.output.push(Output::Move(CursorPoint {
                            at: now.saturating_sub(run.start).min(u64::from(u32::MAX)) as u32,
                            x,
                            y,
                        }));
                    } else {
                        let k = step.key;
                        let n = &mut self.owners[k as usize];
                        if *n == 0 || k >= UP {
                            self.output.push(Output::Key(k, true))
                        }
                        *n += 1;
                        lane.held = Some(k);
                        lane.due = if r.mode == Mode::Hold {
                            None
                        } else {
                            Some(now + step.ms as u64)
                        };
                        break;
                    }
                    lane.index += 1;
                    let next = if r.steps.get(lane.index).is_some_and(Step::is_wait) {
                        lane.skip_waits(r, now)
                    } else if lane.index < r.steps.len() {
                        t + u64::from(step.gap)
                    } else {
                        now
                    };
                    if lane.index < r.steps.len() {
                        lane.due = Some(next);
                    } else if r.mode == Mode::Repeat {
                        lane.start_round(r, (lane.base + u64::from(r.period)).max(next).max(now));
                    } else {
                        lane.due = (next > now).then_some(next);
                    }
                }
                live |= lane.held.is_some() || lane.due.is_some();
            }
            if !live && binding.loop_all {
                // Re-arm only after the last release, trailing wait and pointer
                // sample. A single position at t=0 must never busy-loop.
                let min_gap = if binding.duration() == 0 { 16 } else { 0 };
                run.start = now + u64::from(binding.loop_gap_ms).max(min_gap);
                run.cursor = 0;
                for (lane, row) in run.lanes.iter_mut().zip(&binding.rows) {
                    lane.start_round(row, run.start);
                }
                return true;
            }
            live
        })
    }
}
fn release(owners: &mut [u16; INPUT_COUNT], output: &mut Vec<Output>, key: u16) {
    let n = &mut owners[key as usize];
    *n -= 1;
    if *n == 0 && key < UP {
        output.push(Output::Key(key, false))
    }
}

/// Explicit recording stores key spans, with overlapping spans separated into concurrent rows.
#[derive(Default)]
pub struct Recording {
    pub start: Tick,
    held: BTreeMap<u16, Tick>,
    events: Vec<(Tick, Tick, u16)>,
    points: Vec<CursorPoint>,
}
impl Recording {
    pub fn new(start: Tick) -> Self {
        Self {
            start,
            ..Default::default()
        }
    }
    pub fn position(&mut self, x: u16, y: u16, t: Tick, anchor: bool) {
        let at = t.saturating_sub(self.start).min(300_000) as u32;
        let point = CursorPoint { at, x, y };
        if let Some(last) = self.points.last_mut() {
            if last.at > at {
                return;
            }
            if last.at == at {
                *last = point;
                return;
            }
            if !anchor && last.x == x && last.y == y {
                return;
            }
        }
        if self.points.len() < MAX_POINTS {
            self.points.push(point);
        }
    }
    pub fn full(&self) -> bool {
        self.events.len() + self.held.len() >= 1024 || self.points.len() >= MAX_POINTS
    }
    pub fn input(&mut self, k: u16, down: bool, t: Tick) {
        if !KEYS.contains(&k) || (down && self.full()) {
            return;
        }
        if k >= UP {
            self.events.push((t, t + 1, k))
        } else if down {
            self.held.entry(k).or_insert(t);
        } else if let Some(a) = self.held.remove(&k) {
            self.events.push((a, t.max(a + 1), k))
        }
    }
    pub fn finish(mut self, t: Tick) -> (Vec<Row>, Vec<CursorPoint>) {
        for (&k, &start) in &self.held {
            self.events.push((start, t.max(start + 1), k))
        }
        self.events.sort_by_key(|e| e.0);
        let first_key = self.events.first().map(|e| e.0);
        let first_move = self.points.first().map(|p| self.start + u64::from(p.at));
        let first = first_key
            .into_iter()
            .chain(first_move)
            .min()
            .unwrap_or(self.start);
        for p in &mut self.points {
            p.at = p.at.saturating_sub(first.saturating_sub(self.start) as u32);
        }
        let mut rows: Vec<Row> = vec![];
        let mut ends = vec![];
        for (a, b, k) in self.events {
            let step = Step {
                target: None,
                key: k,
                ms: (b - a) as u32,
                gap: 0,
            };
            if let Some(i) = ends
                .iter()
                .enumerate()
                .position(|(i, &end)| end <= a && rows[i].steps.len() < 1024)
            {
                rows[i].steps.last_mut().unwrap().gap = (a - ends[i]) as u32;
                rows[i].steps.push(step);
                ends[i] = b
            } else {
                rows.push(Row {
                    steps: if a > first {
                        vec![Step::wait((a - first) as u32), step]
                    } else {
                        vec![step]
                    },
                    mode: Mode::Once,
                    period: 100,
                });
                ends.push(b)
            }
        }
        (rows, self.points)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Engine {
        let mut d = Desk::default();
        d.plans[0].binds = vec![
            Bind::preset(1, 112),
            Bind::preset(1, 113),
            Bind::preset(2, 114),
        ];
        let mut e = Engine::new(d);
        e.focus(true);
        e
    }
    #[test]
    fn moves_share_timing_with_waits_and_repeating_clicks() {
        let mut e = sample();
        let b = &mut e.desk.plans[0].binds[0];
        let mut m = Step::move_to([1, 2]);
        m.gap = 10;
        let mut click = b.rows[0].steps[0].clone();
        click.gap = 0;
        b.rows[0].mode = Mode::Repeat;
        b.rows[0].period = 80;
        b.rows[0].steps = vec![
            m,
            Step::wait(5),
            click,
            Step::move_to([3, 4]),
            Step::wait(10),
        ];
        assert_eq!(b.duration(), 55);
        e.desk.validate().unwrap();
        e.trigger(112, 10);
        for t in [15, 55, 90, 95] {
            assert_eq!(e.next(), Some(t));
            e.advance(t);
        }
        e.focus(false);
        assert_eq!(
            e.output,
            [
                Output::Move(CursorPoint { at: 0, x: 1, y: 2 }),
                Output::Key(2, true),
                Output::Key(2, false),
                Output::Move(CursorPoint { at: 45, x: 3, y: 4 }),
                Output::Move(CursorPoint { at: 80, x: 1, y: 2 }),
                Output::Key(2, true),
                Output::Key(2, false)
            ]
        );
        assert_eq!(e.next(), None);
    }
    #[test]
    fn move_only_loop_competes_with_track_and_is_bounded() {
        let mut e = sample();
        let b = &mut e.desk.plans[0].binds[0];
        b.rows[0].mode = Mode::Once;
        b.rows[0].steps = vec![Step::move_to([5, 7])];
        b.loop_all = true;
        e.desk.plans[0].binds[1].track = vec![CursorPoint {
            at: 200,
            x: 9,
            y: 8,
        }];
        e.desk.validate().unwrap();
        e.trigger(112, 0);
        assert_eq!(e.next(), Some(16));
        e.trigger(113, 5);
        assert_eq!(e.active().collect::<Vec<_>>(), [1]);
        e.trigger(112, 12);
        assert_eq!(e.active().collect::<Vec<_>>(), [0]);
        e.trigger(112, 13);
        assert!(!e.running());
        let mut invalid = Step::move_to([0, 0]);
        invalid.target = None;
        e.desk.plans[0].binds[0].rows[0].steps[0] = invalid;
        assert!(e.desk.validate().is_err());
    }
    #[test]
    fn move_then_press_in_same_tick_preserves_order_and_stop_releases_hold() {
        let mut e = sample();
        e.desk.plans[0].binds[0].rows[0]
            .steps
            .insert(0, Step::move_to([0, 65535]));
        e.desk.validate().unwrap();
        e.trigger(112, 10);
        e.trigger(112, 60);
        assert_eq!(
            e.output,
            [
                Output::Move(CursorPoint {
                    at: 0,
                    x: 0,
                    y: 65535
                }),
                Output::Key(2, true),
                Output::Key(2, false)
            ]
        );
    }
    #[test]
    fn drag_moves_before_each_button_edge_and_keeps_original_timing() {
        let mut r = Recording::new(1000);
        r.position(2, 4, 1040, false);
        r.position(2, 4, 1045, false);
        r.position(20, 30, 1050, true);
        r.input(1, true, 1050);
        r.position(70, 80, 1065, false);
        r.position(90, 95, 1080, true);
        r.input(1, false, 1080);
        r.position(120, 150, 1090, false);
        let (rows, track) = r.finish(1100);
        assert_eq!(
            track.iter().map(|p| p.at).collect::<Vec<_>>(),
            [0, 10, 25, 40, 50]
        );
        let mut e = sample();
        let b = &mut e.desk.plans[0].binds[0];
        b.rows = rows;
        b.track = track.clone();
        e.desk.validate().unwrap();
        e.trigger(112, 200);
        assert_eq!(e.output, [Output::Move(track[0])]);
        for (i, t) in [(1, 210), (2, 225), (3, 240), (4, 250)] {
            e.output.clear();
            assert_eq!(e.next(), Some(t));
            e.advance(t);
            let mut expected = vec![Output::Move(track[i])];
            if i == 1 || i == 3 {
                expected.push(Output::Key(1, i == 1));
            }
            assert_eq!(e.output, expected);
        }
        assert!(!e.running());
        e.output.clear();
        e.trigger(112, 500);
        e.advance(510);
        e.output.clear();
        e.focus(false);
        e.advance(900);
        assert_eq!(e.output, [Output::Key(1, false)]);
        assert_eq!(e.next(), None);
    }
    #[test]
    fn loop_waits_for_all_rows_and_the_trailing_wait_then_rewinds_mouse() {
        let mut r = Recording::new(0);
        r.position(1, 2, 0, true);
        r.input(1, true, 0);
        r.input(65, true, 5);
        r.position(8, 9, 10, true);
        r.input(1, false, 10);
        r.input(65, false, 20);
        let (mut rows, track) = r.finish(21);
        rows[1].steps.push(Step::wait(7));
        let mut e = sample();
        let b = &mut e.desk.plans[0].binds[0];
        b.rows = rows;
        b.track = track.clone();
        b.loop_all = true;
        b.loop_gap_ms = 13;
        assert_eq!(b.duration(), 27);
        e.desk.validate().unwrap();
        e.trigger(112, 100);
        for start in [100, 140, 180] {
            if start > 100 {
                assert_eq!(e.next(), Some(start));
                e.advance(start);
            }
            assert_eq!(e.output, [Output::Move(track[0]), Output::Key(1, true)]);
            e.output.clear();
            for t in [5, 10, 20, 27] {
                assert_eq!(e.next(), Some(start + t));
                e.advance(start + t);
            }
            assert_eq!(
                e.output,
                [
                    Output::Key(65, true),
                    Output::Move(track[1]),
                    Output::Key(1, false),
                    Output::Key(65, false)
                ]
            );
            e.output.clear();
        }
        assert!(e.running());
        e.trigger(112, 215);
        assert_eq!(e.next(), None);
        e.advance(500);
        assert!(e.output.is_empty());
    }
    #[test]
    fn loop_waits_for_longer_track_and_releases_on_stop() {
        let mut e = sample();
        let b = &mut e.desk.plans[0].binds[2];
        b.rows.truncate(1);
        b.rows[0].steps.truncate(1);
        let start = CursorPoint { at: 0, x: 1, y: 2 };
        let end = CursorPoint {
            at: 120,
            x: 8,
            y: 9,
        };
        b.track = vec![start, end];
        b.loop_all = true;
        e.trigger(114, 0);
        e.advance(40);
        assert_eq!(e.next(), Some(120));
        e.output.clear();
        e.advance(120);
        assert_eq!(e.next(), Some(120));
        e.advance(120);
        e.trigger(114, 122);
        assert_eq!(
            e.output,
            [
                Output::Move(end),
                Output::Move(start),
                Output::Key(50, true),
                Output::Key(50, false)
            ]
        );
        assert!(!e.running());
    }
    #[test]
    fn loop_keys_only_muted_track_loss_of_focus_and_emergency() {
        let mut e = sample();
        let b = &mut e.desk.plans[0].binds[2];
        b.track = vec![CursorPoint {
            at: 1000,
            x: 1,
            y: 2,
        }];
        b.mute_track = true;
        b.loop_all = true;
        b.rows[0].steps.truncate(1);
        b.rows[0].steps.insert(0, Step::wait(10));
        assert_eq!(b.duration(), 50);
        e.trigger(114, 0);
        for t in [10, 50, 60] {
            assert_eq!(e.next(), Some(t));
            e.advance(t);
        }
        e.focus(false);
        assert_eq!(
            e.output,
            [
                Output::Key(50, true),
                Output::Key(50, false),
                Output::Key(50, true),
                Output::Key(50, false)
            ]
        );
        assert_eq!(e.next(), None);
        e.focus(true);
        e.trigger(114, 100);
        e.advance(110);
        e.trigger(e.desk.emergency, 115);
        assert!(!e.running());
        assert_eq!(e.output.last(), Some(&Output::Key(50, false)));
    }
    #[test]
    fn single_point_loop_is_bounded_and_invalid_mixed_modes_rejected() {
        let mut e = sample();
        e.desk.plans[0].binds[0].loop_all = true;
        assert!(e.desk.validate().is_err());
        let b = &mut e.desk.plans[0].binds[0];
        b.rows.clear();
        b.track = vec![CursorPoint { at: 0, x: 1, y: 2 }];
        e.desk.validate().unwrap();
        e.trigger(112, 5);
        assert_eq!(e.next(), Some(21));
        e.advance(21);
        assert_eq!(e.output.len(), 2);
        e.advance(30000);
        assert!(e.next().unwrap() > 30000);
    }
    #[test]
    fn late_wake_does_not_click_at_the_end_of_a_drag() {
        let mut r = Recording::new(0);
        r.position(1, 1, 0, false);
        r.position(2, 2, 10, true);
        r.input(1, true, 10);
        r.position(3, 3, 20, true);
        r.input(1, false, 20);
        r.position(4, 4, 25, false);
        let (rows, track) = r.finish(30);
        let mut e = sample();
        let b = &mut e.desk.plans[0].binds[0];
        b.rows = rows;
        b.track = track.clone();
        e.trigger(112, 0);
        e.output.clear();
        e.advance(35);
        assert_eq!(e.output, [Output::Move(track[1]), Output::Key(1, true)]);
        assert_eq!(e.next(), Some(45));
        e.output.clear();
        e.advance(50);
        assert_eq!(e.output, [Output::Move(track[2]), Output::Key(1, false)]);
        assert_eq!(e.next(), Some(55));
        e.advance(55);
        assert!(!e.running());
    }
    #[test]
    fn cursor_has_one_owner_and_can_be_muted() {
        let mut e = sample();
        for b in &mut e.desk.plans[0].binds[..2] {
            b.track = vec![
                CursorPoint { at: 10, x: 0, y: 0 },
                CursorPoint {
                    at: 15,
                    x: 11,
                    y: 12,
                },
            ];
        }
        e.trigger(112, 0);
        e.trigger(113, 4);
        assert_eq!(e.active().collect::<Vec<_>>(), [1]);
        e.output.clear();
        e.advance(20);
        assert_eq!(
            e.output,
            [Output::Move(CursorPoint {
                at: 15,
                x: 11,
                y: 12
            })]
        );
        e.stop();
        e.output.clear();
        e.desk.plans[0].binds[0].mute_track = true;
        e.trigger(112, 50);
        assert_eq!(e.next(), None);
        assert_eq!(e.output, [Output::Key(2, true)]);
    }
    #[test]
    fn record_mouse_wheel_and_keep_distinct_click_anchors() {
        let mut r = Recording::new(10);
        r.position(12, 1, 11, false);
        r.position(12, 2, 11, true);
        r.input(WHEEL_LEFT, true, 11);
        r.position(12, 2, 21, true);
        r.input(WHEEL_RIGHT, true, 21);
        let (rows, track) = r.finish(40);
        assert_eq!(track.len(), 2);
        assert_eq!(track[0].y, 2);
        assert_eq!(rows[0].steps[1].key, WHEEL_RIGHT);
        let mut e = sample();
        e.desk.plans[0].binds[0].rows = rows;
        e.trigger(112, 0);
        e.advance(1);
        e.advance(10);
        e.advance(11);
        assert_eq!(
            e.output,
            [
                Output::Key(WHEEL_LEFT, true),
                Output::Key(WHEEL_RIGHT, true)
            ]
        );
    }
    #[test]
    fn shared_ownership() {
        let mut e = sample();
        e.trigger(112, 0);
        e.trigger(113, 2);
        assert_eq!(e.next(), None);
        e.trigger(112, 3);
        assert_eq!(e.output, [Output::Key(2, true)]);
        e.trigger(113, 4);
        assert_eq!(e.output, [Output::Key(2, true), Output::Key(2, false)])
    }
    #[test]
    fn stop_allows_next_shortcut_without_manual_reset() {
        let mut e = sample();
        e.trigger(112, 0);
        e.focus(false);
        e.trigger(112, 2);
        assert!(!e.running());
        e.focus(true);
        e.trigger(112, 3);
        e.trigger(19, 4);
        assert!(!e.running());
        assert_eq!(
            e.output,
            [
                Output::Key(2, true),
                Output::Key(2, false),
                Output::Key(2, true),
                Output::Key(2, false)
            ]
        );
        e.trigger(112, 5);
        assert!(e.running());
    }
    #[test]
    fn suspended_hold_resumes_once_and_taps_do_not_replay() {
        let mut e = sample();
        e.trigger(112, 0);
        e.trigger(113, 0);
        e.trigger(114, 0);
        e.suspend();
        assert_eq!(e.next(), None);
        e.advance(800);
        assert!(e.output.is_empty());
        e.resume(800);
        assert_eq!(e.output, [Output::Key(2, true)]);
        assert_eq!(e.next(), Some(840));
        e.advance(840);
        assert_eq!(e.next(), Some(900));
        e.advance(900);
        assert_eq!(e.output, [Output::Key(2, true), Output::Key(51, true)]);
        e.stop();
        assert_eq!(e.owners, [0; INPUT_COUNT]);
    }
    #[test]
    fn lock_preserves_motion_wait_and_loop_schedule() {
        let mut e = sample();
        let b = &mut e.desk.plans[0].binds[0];
        *b = Bind::preset(0, 112);
        b.track = vec![CursorPoint {
            at: 60,
            x: 11,
            y: 22,
        }];
        e.trigger(112, 0);
        e.advance(40);
        e.suspend();
        e.resume(1200);
        assert_eq!(e.next(), Some(1260));
        e.advance(1260);
        assert!(matches!(e.output[..], [Output::Move(_)]));
        assert_eq!(e.next(), Some(1300));
        e.advance(1300);
        assert_eq!(e.output.last(), Some(&Output::Key(70, true)));
    }
    #[test]
    fn once_retrigger() {
        let mut e = sample();
        e.trigger(114, 0);
        e.trigger(114, 15);
        assert_eq!(e.next(), Some(40));
        while let Some(t) = e.next() {
            e.advance(t)
        }
        assert_eq!(e.output.len(), 6);
        assert!(!e.running())
    }
    #[test]
    fn recording() {
        let mut r = Recording::default();
        r.input(2, true, 20);
        r.input(65, true, 25);
        r.input(65, false, 28);
        r.input(66, true, 40);
        let (rows, _) = r.finish(50);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].steps[0], Step::wait(5));
        assert_eq!(rows[1].steps[1].gap, 12);
        assert_eq!(rows[0].duration(), 30)
    }
    #[test]
    fn all_waits_repeat_in_place() {
        let mut e = sample();
        let r = &mut e.desk.plans[0].binds[0].rows[0];
        r.steps = vec![
            Step::wait(10),
            Step::wait(5),
            Step {
                target: None,
                key: 65,
                ms: 2,
                gap: 60,
            },
            Step::wait(8),
            Step::wait(12),
            Step {
                target: None,
                key: 66,
                ms: 3,
                gap: 60,
            },
            Step::wait(6),
        ];
        r.mode = Mode::Repeat;
        r.period = 46;
        assert_eq!(r.timing(), (5, 41));
        assert!(e.desk.validate().is_ok());
        e.trigger(112, 0);
        assert!(e.output.is_empty());
        for (at, key, down) in [
            (15, 65, true),
            (17, 65, false),
            (37, 66, true),
            (40, 66, false),
            (61, 65, true),
            (63, 65, false),
            (83, 66, true),
            (86, 66, false),
            (107, 65, true),
            (109, 65, false),
        ] {
            assert_eq!(e.next(), Some(at));
            e.advance(at);
            assert_eq!(e.output, [Output::Key(key, down)]);
            e.output.clear();
        }
        e.trigger(112, 110);
        assert!(!e.running());
        assert!(e.output.is_empty());
        assert_eq!(e.next(), None);
    }
    #[test]
    fn old_startup_setting_is_a_normal_repeated_wait() {
        let mut e = sample();
        let row: Row = serde_json::from_str(
            r#"{"mode":"Repeat","period":30,"delay":25,"steps":[{"key":70,"ms":10,"gap":0}]}"#,
        )
        .unwrap();
        assert_eq!(row.period, 35);
        assert!(serde_json::to_value(&row).unwrap().get("delay").is_none());
        e.desk.plans[0].binds[0].rows[0] = row;
        e.trigger(112, 0);
        for t in [25, 35, 60, 70, 95] {
            assert_eq!(e.next(), Some(t));
            e.advance(t);
        }
        assert_eq!(
            e.output,
            [
                Output::Key(70, true),
                Output::Key(70, false),
                Output::Key(70, true),
                Output::Key(70, false),
                Output::Key(70, true)
            ]
        );
    }
    #[test]
    fn trailing_wait_finishes_once_and_survives_late_release() {
        let mut e = sample();
        let r = &mut e.desk.plans[0].binds[0].rows[0];
        r.mode = Mode::Once;
        r.steps.push(Step::wait(12));
        e.trigger(112, 0);
        e.advance(45);
        assert_eq!(e.next(), Some(57));
        assert!(e.running());
        e.advance(57);
        assert!(!e.running());
        assert_eq!(e.output, [Output::Key(2, true), Output::Key(2, false)]);
    }
    #[test]
    fn cancel_delayed_hold_and_reject_wait_only_actions() {
        let mut e = sample();
        let r = &mut e.desk.plans[0].binds[1].rows[0];
        r.steps.insert(0, Step::wait(15));
        assert!(r.check().is_ok());
        e.trigger(113, 0);
        e.trigger(113, 4);
        assert!(e.output.is_empty());
        assert_eq!(e.next(), None);
        e.trigger(113, 5);
        e.advance(20);
        e.stop();
        assert_eq!(e.output, [Output::Key(2, true), Output::Key(2, false)]);
        let r = &mut e.desk.plans[0].binds[1].rows[0];
        r.steps.push(Step::wait(15));
        assert!(r.check().is_err());
        r.mode = Mode::Repeat;
        r.steps = vec![Step::wait(15)];
        assert!(r.check().is_err());
        assert!(!trigger(WAIT));
    }
    #[test]
    fn held_when_focus_returns() {
        let mut e = sample();
        assert!(e.edge(112, true));
        assert!(!e.edge(112, true));
        assert!(!e.edge(112, false));
        assert!(e.edge(112, true))
    }
    #[test]
    fn invalid() {
        let mut e = sample();
        e.desk.plans[0].binds[0].hot = 113;
        assert!(e.desk.validate().is_err());
        let mut r = Bind::preset(0, 112).rows.remove(0);
        r.period = 1;
        assert!(r.check().is_err())
    }
}
#[cfg(test)]
mod cadence {
    use super::*;
    #[test]
    fn independent_periods() {
        let mut d = Desk::default();
        let mut b = Bind::preset(1, 112);
        for (k, period) in [(70, 10), (49, 1500), (50, 1000)] {
            b.rows.push(Row {
                mode: Mode::Repeat,
                period,
                steps: vec![Step {
                    target: None,
                    key: k,
                    ms: 1,
                    gap: 0,
                }],
            })
        }
        d.plans[0].binds.push(b);
        let mut e = Engine::new(d);
        e.focus(true);
        e.trigger(112, 0);
        let mut n = [0usize; INPUT_COUNT];
        let mut t = 0;
        loop {
            for event in e.output.drain(..) {
                if let Output::Key(k, true) = event {
                    let p = match k {
                        70 => 10,
                        49 => 1500,
                        50 => 1000,
                        _ => 0,
                    };
                    assert_eq!(t, n[k as usize] as u64 * p);
                    n[k as usize] += 1
                }
            }
            let next = e.next().unwrap();
            if next >= 10000 {
                break;
            }
            t = next;
            e.advance(t)
        }
        assert_eq!([n[2], n[70], n[49], n[50]], [1, 1000, 7, 10]);
        e.trigger(112, 10000);
        assert_eq!(e.output, [Output::Key(2, false)]);
        assert_eq!(e.next(), None)
    }
    #[test]
    fn late_wake_is_bounded() {
        let mut d = Desk::default();
        d.plans[0].binds.push(Bind::preset(0, 112));
        let mut e = Engine::new(d);
        e.focus(true);
        e.trigger(112, 0);
        e.advance(20000);
        assert_eq!(e.output.len(), 3);
        assert_eq!(e.next(), Some(20040))
    }
}
