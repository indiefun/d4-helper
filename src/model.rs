use serde::{Deserialize, Serialize};
use std::os::windows::ffi::OsStrExt;
use std::{collections::HashSet, fs, path::Path};
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
pub type Result<T> = std::result::Result<T, String>;
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Desk {
    pub version: u8,
    pub active: usize,
    pub plans: Vec<Plan>,
    pub overlay: bool,
    pub opacity: u8,
    pub record: u16,
    #[serde(default)]
    pub pointer: PointerMode,
    pub emergency: u16,
    #[serde(default)]
    pub window_lock: u16,
    pub limit: u32,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Plan {
    pub name: String,
    pub process: String,
    pub title: String,
    pub binds: Vec<Bind>,
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerMode {
    Buttons,
    Clicks,
    #[default]
    Path,
}
// Fractions of the game client area, independent of window position and DPI.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorPoint {
    pub at: u32,
    pub x: u16,
    pub y: u16,
}
pub const MAX_POINTS: usize = 22_000;
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Bind {
    pub name: String,
    pub hot: u16,
    pub on: bool,
    pub rows: Vec<Row>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub track: Vec<CursorPoint>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute_track: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loop_all: bool,
    #[serde(default, skip_serializing_if = "zero_ms")]
    pub loop_gap_ms: u32,
}
fn zero_ms(ms: &u32) -> bool {
    *ms == 0
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Once,
    Repeat,
    Hold,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(from = "SavedRow")]
pub struct Row {
    pub mode: Mode,
    pub period: u32,
    pub steps: Vec<Step>,
}
// Read older desk.json files without keeping a separate startup timer.
#[derive(Deserialize)]
struct SavedRow {
    mode: Mode,
    period: u32,
    steps: Vec<Step>,
    #[serde(default)]
    delay: u32,
}
impl From<SavedRow> for Row {
    fn from(old: SavedRow) -> Self {
        let mut row = Self {
            mode: old.mode,
            period: old.period,
            steps: old.steps,
        };
        if old.delay > 0 {
            row.steps.insert(0, Step::wait(old.delay));
            if row.mode == Mode::Repeat {
                row.period = row.period.max(row.duration().min(3_600_000) as u32);
            }
        }
        row
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Step {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<[u16; 2]>,
    pub key: u16,
    pub ms: u32,
    pub gap: u32,
}
// Zero is reserved for a timed step. It is never a selectable input or a trigger.
pub const WAIT: u16 = 0;
// Outside the Windows input range. Older versions reject this instead of sending a key.
pub const MOVE: u16 = 260;
impl Step {
    pub fn wait(ms: u32) -> Self {
        Self {
            target: None,
            key: WAIT,
            ms,
            gap: 0,
        }
    }
    pub fn move_to(target: [u16; 2]) -> Self {
        Self {
            key: MOVE,
            target: Some(target),
            ms: 0,
            gap: 0,
        }
    }
    pub fn is_wait(&self) -> bool {
        self.key == WAIT
    }
    pub fn label(&self) -> String {
        if self.is_wait() {
            format!("等待 {}", time(self.ms))
        } else if self.target.is_some() {
            "移动鼠标".into()
        } else {
            key(self.key)
        }
    }
}
pub const UP: u16 = 256;
pub const DOWN: u16 = 257;
pub const WHEEL_LEFT: u16 = 258;
pub const WHEEL_RIGHT: u16 = 259;
pub const INPUT_COUNT: usize = WHEEL_RIGHT as usize + 1;
pub const KEYS: &[u16] = &[
    1,
    2,
    4,
    5,
    6,
    49,
    50,
    51,
    52,
    53,
    54,
    55,
    56,
    57,
    48,
    65,
    66,
    67,
    68,
    69,
    70,
    71,
    72,
    73,
    74,
    75,
    76,
    77,
    78,
    79,
    80,
    81,
    82,
    83,
    84,
    85,
    86,
    87,
    88,
    89,
    90,
    32,
    9,
    13,
    16,
    17,
    18,
    8,
    20,
    27,
    33,
    34,
    35,
    36,
    37,
    38,
    39,
    40,
    45,
    46,
    112,
    113,
    114,
    115,
    116,
    117,
    118,
    119,
    120,
    121,
    122,
    123,
    19,
    UP,
    DOWN,
    WHEEL_LEFT,
    WHEEL_RIGHT,
    192,
    189,
    187,
    219,
    221,
    220,
    186,
    222,
    188,
    190,
    191,
    96,
    97,
    98,
    99,
    100,
    101,
    102,
    103,
    104,
    105,
    106,
    107,
    109,
    110,
    111,
    144,
    145,
    124,
    125,
    126,
    127,
    128,
    129,
    130,
    131,
    132,
    133,
    134,
    135,
];
pub fn key(k: u16) -> String {
    match k {
        1 => "左键",
        2 => "右键",
        4 => "中键",
        5 => "侧键 1",
        6 => "侧键 2",
        8 => "退格",
        9 => "Tab",
        13 => "Enter",
        16 => "Shift",
        17 => "Ctrl",
        18 => "Alt",
        19 => "Pause",
        20 => "Caps Lock",
        27 => "Esc",
        32 => "空格",
        33 => "PageUp",
        34 => "PageDown",
        35 => "End",
        36 => "Home",
        37 => "←",
        38 => "↑",
        39 => "→",
        40 => "↓",
        45 => "Insert",
        46 => "Delete",
        UP => "滚轮上",
        DOWN => "滚轮下",
        WHEEL_LEFT => "滚轮左",
        WHEEL_RIGHT => "滚轮右",
        96..=105 => return format!("小键盘 {}", k - 96),
        106 => "小键盘 *",
        107 => "小键盘 +",
        109 => "小键盘 -",
        110 => "小键盘 .",
        111 => "小键盘 /",
        112..=135 => return format!("F{}", k - 111),
        144 => "Num Lock",
        145 => "Scroll Lock",
        186 => ";",
        187 => "=",
        188 => ",",
        189 => "-",
        190 => ".",
        191 => "/",
        192 => "`",
        219 => "[",
        220 => "\\",
        221 => "]",
        222 => "'",
        48..=57 | 65..=90 => return (k as u8 as char).to_string(),
        _ => "未设置",
    }
    .into()
}
pub fn trigger(k: u16) -> bool {
    KEYS.contains(&k) && k > 2 && k < UP
}
pub fn time(ms: u32) -> String {
    if ms >= 1000 && ms.is_multiple_of(100) {
        format!("{} 秒", ms as f64 / 1000.)
    } else {
        format!("{ms} 毫秒")
    }
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            version: 1,
            active: 0,
            plans: vec![Plan::new("我的方案")],
            overlay: true,
            opacity: 85,
            record: 123,
            pointer: PointerMode::default(),
            emergency: 19,
            window_lock: 122,
            limit: 60,
        }
    }
}
impl Plan {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            process: "Diablo IV.exe".into(),
            title: String::new(),
            binds: vec![],
        }
    }
    pub fn matches(&self, exe: &str, title: &str) -> bool {
        !exe.is_empty()
            && self.process.eq_ignore_ascii_case(exe)
            && (self.title.is_empty() || title.to_lowercase().contains(&self.title.to_lowercase()))
    }
}
impl Bind {
    // Older automatic recording names repeated the hotkey already shown beside them.
    pub fn display_name(&self) -> &str {
        if let Some((label, suffix)) = self.name.split_once(" · ")
            && matches!(label, "录制" | "鼠标录制")
            && suffix == key(self.hot)
        {
            label
        } else {
            &self.name
        }
    }
    pub fn moves_pointer(&self) -> bool {
        !self.motion().is_empty()
            || self
                .rows
                .iter()
                .any(|r| r.steps.iter().any(|s| s.target.is_some()))
    }
    pub fn motion(&self) -> &[CursorPoint] {
        if self.mute_track { &[] } else { &self.track }
    }
    pub fn duration(&self) -> u64 {
        self.rows
            .iter()
            .map(Row::duration)
            .max()
            .unwrap_or(0)
            .max(self.motion().last().map_or(0, |p| u64::from(p.at)))
    }
    pub fn can_loop_all(&self) -> bool {
        self.rows.iter().all(|r| r.mode == Mode::Once)
    }
    pub fn persistent(&self) -> bool {
        self.loop_all || !self.can_loop_all()
    }
    pub fn preset(i: usize, hot: u16) -> Self {
        let (name, mode, list) = match i {
            0 => ("自动交互", Mode::Repeat, vec![70]),
            1 => ("持续按住", Mode::Hold, vec![2]),
            2 => ("一键连招", Mode::Once, vec![50, 51, 52]),
            _ => ("单次按键", Mode::Once, vec![84]),
        };
        Self {
            name: name.into(),
            on: true,
            hot,
            track: Vec::new(),
            mute_track: false,
            loop_all: false,
            loop_gap_ms: 0,
            rows: vec![Row {
                mode,
                period: if i == 2 { 1000 } else { 100 },
                steps: list
                    .into_iter()
                    .map(|key| Step {
                        target: None,
                        key,
                        ms: 40,
                        gap: 60,
                    })
                    .collect(),
            }],
        }
    }
}
impl Row {
    pub fn can_hold(&self) -> bool {
        self.steps.split_last().is_some_and(|(last, before)| {
            !last.is_wait()
                && last.key < UP
                && before.iter().all(|s| s.is_wait() || s.target.is_some())
        })
    }
    // Explicit waits replace the preceding key's implicit gap. Preserve the gap
    // on the key so moving or removing the wait restores the original timing.
    pub fn timing(&self) -> (u64, u64) {
        let mut holds = 0;
        let mut waits = 0;
        for (i, s) in self.steps.iter().enumerate() {
            if s.is_wait() {
                waits += u64::from(s.ms);
            } else {
                holds += u64::from(s.ms);
                if self.steps.get(i + 1).is_some_and(|next| !next.is_wait()) {
                    waits += u64::from(s.gap);
                }
            }
        }
        (holds, waits)
    }
    pub fn duration(&self) -> u64 {
        let (holds, gaps) = self.timing();
        holds + gaps
    }
    pub fn rest(&self) -> u32 {
        u64::from(self.period).saturating_sub(self.duration()) as u32
    }
    pub fn set_rest(&mut self, rest: u32) {
        self.period = (self.duration() + u64::from(rest)).min(3_600_000) as u32;
    }
    pub fn summary(&self) -> String {
        let steps = &self.steps;
        let mut s = steps
            .iter()
            .take(7)
            .map(Step::label)
            .collect::<Vec<_>>()
            .join(" → ");
        if steps.len() > 7 {
            s += &format!(" … 共 {} 步", steps.len())
        }
        s
    }
    pub fn rhythm(&self) -> String {
        match self.mode {
            Mode::Once if self.steps.len() == 1 && self.steps[0].target.is_some() => {
                "立即移动".into()
            }
            Mode::Once if self.steps.len() == 1 && self.steps[0].key < UP => {
                format!("按住 {}", time(self.steps[0].ms))
            }
            Mode::Once if self.steps.len() > 1 => format!("共 {}", time(self.duration() as u32)),
            Mode::Once => "滚动一次".into(),
            Mode::Repeat => format!("每 {} 一次", time(self.period)),
            Mode::Hold => "持续按住".into(),
        }
    }
    pub fn check(&self) -> Result<()> {
        if self.steps.is_empty()
            || self.steps.len() > 1024
            || self.period > 3600000
            || self.duration() > 3600000
        {
            return Err("每行动作须有 1–1024 步，时长不超过一小时".into());
        }
        if self.steps.iter().all(Step::is_wait) {
            return Err("请至少添加一个按键或鼠标移动".into());
        }
        if self.mode == Mode::Hold && !self.can_hold() {
            return Err("持续按住只能选择一个按键，不能选择滚轮".into());
        }
        if self.mode == Mode::Repeat && self.period == 0 {
            return Err("重复执行至少需要 1 毫秒".into());
        }
        if self.mode == Mode::Repeat && (self.period as u64) < self.duration() {
            return Err(format!(
                "一轮需要 {} 毫秒，请调大周期或缩短按住时间",
                self.duration()
            ));
        }
        if self.steps.iter().any(|s| {
            if s.target.is_some() || s.key == MOVE {
                return s.key != MOVE || s.target.is_none() || s.ms != 0 || s.gap > 3_600_000;
            }
            (if s.is_wait() {
                s.gap != 0
            } else {
                !KEYS.contains(&s.key)
            }) || s.ms == 0
                || s.ms > 3600000
                || s.gap > 3600000
        }) {
            return Err("动作按键或时长无效，按住至少 1 毫秒".into());
        }
        Ok(())
    }
}
impl Desk {
    /// Generated on first launch only. New user plans stay empty.
    pub fn starter() -> Self {
        let mut desk = Self::default();
        let plan = &mut desk.plans[0];
        plan.name = "入门示例".into();
        for (i, name) in ["自动连按 F", "持续按住右键", "顺序连招 2 → 3 → 4"]
            .into_iter()
            .enumerate()
        {
            let mut bind = Bind::preset(i, 112 + i as u16);
            bind.name = name.into();
            bind.on = false;
            plan.binds.push(bind);
        }
        desk
    }
    pub fn current(&self) -> &Plan {
        &self.plans[self.active]
    }
    // Never take a key away from an existing shortcut, even on another plan.
    pub fn assign_legacy_lock(&mut self) {
        let k = 122; // F11
        if self.window_lock == 0
            && self.record != k
            && self.emergency != k
            && !self
                .plans
                .iter()
                .any(|p| p.binds.iter().any(|b| b.hot == k))
        {
            self.window_lock = k;
        }
    }
    pub fn free(&self, i: usize) -> u16 {
        (112..124)
            .chain(KEYS.iter().copied())
            .find(|&k| {
                trigger(k)
                    && k != self.record
                    && k != self.emergency
                    && k != self.window_lock
                    && !self.plans[i].binds.iter().any(|b| b.hot == k)
            })
            .unwrap_or(0)
    }
    pub fn validate(&self) -> Result<()> {
        if self.version != 1
            || self.plans.len() > 64
            || self.active >= self.plans.len()
            || !trigger(self.emergency)
            || !trigger(self.record)
            || self.record == self.emergency
            || !(1..=300).contains(&self.limit)
            || !(20..=100).contains(&self.opacity)
        {
            return Err("文件版本、方案数量、录制或紧急停止设置有误".into());
        }
        if self.window_lock != 0
            && (!trigger(self.window_lock)
                || [self.record, self.emergency].contains(&self.window_lock))
        {
            return Err("锁定窗口请使用独立的快捷键，不能与录制或紧急停止共用".into());
        }
        let mut names = HashSet::new();
        for p in &self.plans {
            if p.name.trim().is_empty()
                || !names.insert(p.name.trim())
                || p.name.chars().count() > 48
            {
                return Err("请输入不重复的方案名称（最多 48 字）".into());
            }
            if p.process.len() < 5
                || !p.process.to_lowercase().ends_with(".exe")
                || p.process
                    .contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
                || p.process.eq_ignore_ascii_case("D4Helper.exe")
            {
                return Err("请填写游戏进程名，例如 Diablo IV.exe".into());
            }
            let mut taken = HashSet::from([self.emergency, self.record]);
            if p.binds.len() > 128 {
                return Err("每套方案最多 128 个快捷键".into());
            }
            for b in &p.binds {
                if b.name.trim().is_empty() || b.name.chars().count() > 64 {
                    return Err("请填写快捷键名称（最多 64 字）".into());
                }
                if self.window_lock != 0 && b.hot == self.window_lock {
                    return Err(format!(
                        "「{}」的 {} 与锁定窗口冲突，请在偏好设置中换一个锁窗键",
                        p.name,
                        key(b.hot)
                    ));
                }
                if !trigger(b.hot) || !taken.insert(b.hot) {
                    return Err(format!(
                        "{} 中的 {} 已被占用或无效，请换一个快捷键",
                        p.name,
                        key(b.hot)
                    ));
                }
                if b.loop_all && !b.can_loop_all() {
                    return Err("整段循环前，请先把各行的自动连按或持续按住改为执行一次".into());
                }
                if b.loop_gap_ms > 3_600_000 {
                    return Err("两轮之间最多等待一小时".into());
                }
                if b.rows.is_empty() && b.motion().is_empty() {
                    return Err("至少保留一行动作或一条启用的鼠标轨迹".into());
                }
                if b.rows.len() > 128 {
                    return Err("一个快捷键最多添加 128 行动作".into());
                }
                if b.track.len() > MAX_POINTS
                    || b.track.last().is_some_and(|p| p.at > 300_000)
                    || b.track.windows(2).any(|w| w[0].at >= w[1].at)
                {
                    return Err("鼠标轨迹时间或长度有误".into());
                }
                for r in &b.rows {
                    r.check()?
                }
            }
        }
        Ok(())
    }
    pub fn read(path: &Path) -> Result<Self> {
        let raw = read(path)?;
        let mut d: Self = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        d.assign_legacy_lock();
        d.validate()?;
        Ok(d)
    }
    pub fn open_or_create(path: &Path) -> Result<Self> {
        if !path.try_exists().map_err(|e| e.to_string())? {
            // A concurrent first launch may finish between the check and rename.
            if let Err(err) = Self::starter().create(path)
                && !path.try_exists().map_err(|e| e.to_string())?
            {
                return Err(err);
            }
        }
        // Never try to repair unreadable or invalid user data by resetting it.
        Self::read(path)
    }
    fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        serde_json::to_vec_pretty(self).map_err(|e| e.to_string())
    }
    pub fn create(&self, path: &Path) -> Result<()> {
        write_atomic(path, &self.encode()?, false)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        write(path, &self.encode()?)
    }
}
pub fn read(path: &Path) -> Result<String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 8 * 1024 * 1024 {
        return Err("文件超过 8 MiB".into());
    }
    fs::read_to_string(path)
        .map(|s| s.trim_start_matches('\u{feff}').to_owned())
        .map_err(|e| e.to_string())
}
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    write_atomic(path, bytes, true)
}
fn write_atomic(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("配置超过 8 MiB".into());
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let flags = if replace {
        MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH
    } else {
        MOVEFILE_WRITE_THROUGH
    };
    let result = result.and_then(|_| {
        if unsafe { MoveFileExW(wide(&tmp).as_ptr(), wide(path).as_ptr(), flags) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    });
    if let Err(err) = result {
        let _ = fs::remove_file(&tmp);
        if !replace && err.kind() == std::io::ErrorKind::AlreadyExists {
            return Err("已存在配置，拒绝覆盖".into());
        }
        return Err(err.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_start_creates_once_and_never_resets_an_existing_workspace() {
        let dir = Path::new("target/verification/startup").join(std::process::id().to_string());
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("desk.json");
        assert_eq!(Desk::open_or_create(&path).unwrap(), Desk::starter());
        assert_eq!(Desk::read(&path).unwrap(), Desk::starter());
        let custom = Desk::default();
        custom.save(&path).unwrap();
        let original = fs::read(&path).unwrap();
        assert!(Desk::starter().create(&path).is_err());
        assert_eq!(Desk::open_or_create(&path).unwrap(), custom);
        assert_eq!(fs::read(&path).unwrap(), original);
        for invalid in ["", "{broken", "{}"] {
            fs::write(&path, invalid).unwrap();
            assert!(Desk::open_or_create(&path).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        }
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&dir).unwrap();
    }
    #[test]
    fn starter_examples_are_opt_in_and_new_plans_stay_blank() {
        let d = Desk::starter();
        d.validate().unwrap();
        let b = &d.current().binds;
        assert_eq!(b.len(), 3);
        for (i, mode) in [Mode::Repeat, Mode::Hold, Mode::Once]
            .into_iter()
            .enumerate()
        {
            assert!(!b[i].on && b[i].track.is_empty());
            assert_eq!(b[i].hot, 112 + i as u16);
            assert_eq!(b[i].rows[0].mode, mode);
        }
        assert_eq!(b[0].rows[0].steps[0].key, 70);
        assert_eq!(b[1].rows[0].steps[0].key, 2);
        assert_eq!(
            b[2].rows[0].steps.iter().map(|s| s.key).collect::<Vec<_>>(),
            [50, 51, 52]
        );
        assert!(Plan::new("新方案").binds.is_empty());
    }
    #[test]
    fn legacy_lock_default_respects_every_plan_and_global_key() {
        let root = Path::new("target/verification/window-lock");
        fs::create_dir_all(root).unwrap();
        let path = root.join("legacy.json");
        let mut d = Desk::default();
        for conflict in [false, true] {
            if conflict {
                let mut p = Plan::new("其他角色");
                p.binds.push(Bind::preset(0, 122));
                d.plans.push(p);
            }
            let mut old = serde_json::to_value(&d).unwrap();
            old.as_object_mut().unwrap().remove("window_lock");
            let raw = old.to_string();
            fs::write(&path, &raw).unwrap();
            let read = Desk::read(&path).unwrap();
            assert_eq!(read.window_lock, if conflict { 0 } else { 122 });
            assert_eq!(read.plans, d.plans);
            assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        }
        assert!(d.validate().is_err());
        for k in [d.record, d.emergency, 1, UP] {
            d.window_lock = k;
            assert!(d.validate().is_err());
        }
        d.window_lock = 112;
        d.validate().unwrap();
        assert_eq!(d.free(0), 113);
    }
}
