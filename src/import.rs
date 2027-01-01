//! Import only representable sequences. Never silently discard an input or flatten overlapping clocks.
use crate::model::*;
use serde_json::Value as V;
fn text(v: &V) -> Result<String> {
    v.as_str().map(str::to_owned).ok_or("缺少名称或按键".into())
}
fn number(v: &V) -> Result<u32> {
    if v.is_null() {
        return Ok(0);
    }
    v.as_u64()
        .filter(|i| *i <= 3600000)
        .map(|i| i as u32)
        .ok_or("时间参数不正确".into())
}
fn vk(v: &V) -> Result<u16> {
    let k = text(v)?.to_lowercase();
    let alias = match k.as_str() {
        "left" => 1,
        "right" => 2,
        "middle" => 4,
        "xbutton1" => 5,
        "xbutton2" => 6,
        "space" => 32,
        "backspace" => 8,
        "left_arrow" => 37,
        "right_arrow" => 39,
        "up" => 38,
        "down" => 40,
        _ => 0,
    };
    if alias != 0 {
        return Ok(alias);
    }
    KEYS.iter()
        .copied()
        .find(|&n| key(n).eq_ignore_ascii_case(&k))
        .ok_or(format!("无法识别按键 {k}"))
}
fn flat(n: &V, steps: &mut Vec<Step>, start: &mut u32, budget: &mut i32) -> Result<()> {
    *budget -= 1;
    if *budget < 0 || steps.len() > 1024 {
        return Err("重复展开过多".into());
    }
    let wait = |s: &mut Vec<Step>, a: &mut u32, t: u32| {
        if let Some(last) = s.last_mut() {
            last.gap = last.gap.saturating_add(t)
        } else {
            *a = a.saturating_add(t)
        }
    };
    match n["type"].as_str().unwrap_or("") {
        "sequence" => {
            for c in n["items"].as_array().into_iter().flatten() {
                flat(c, steps, start, budget)?
            }
        }
        "wait" => wait(steps, start, number(&n["wait_ms"])?),
        "repeat" if n["forever"] != true => {
            let count = number(&n["count"])?;
            if !(1..=100).contains(&count) {
                return Err("无效重复次数".into());
            }
            for i in 0..count {
                if i > 0 {
                    wait(steps, start, number(&n["gap_ms"])?)
                }
                flat(&n["body"], steps, start, budget)?
            }
        }
        "tap" | "hold" => {
            let a = &n["action"];
            if !a["x"].is_null() || !a["y"].is_null() || n["forever"] == true {
                return Err("不支持在连续步骤中迁移坐标或无限长按".into());
            }
            let ms = number(&a["duration_ms"])?;
            if n["disabled"] == true {
                wait(steps, start, ms)
            } else {
                steps.push(Step {
                    target: None,
                    key: vk(&a["key"])?,
                    ms,
                    gap: 0,
                })
            }
        }
        _ => return Err("无法无损转换嵌套并行、光标轨迹或未知动作，原文件保持不变".into()),
    }
    Ok(())
}
fn unwrap(mut n: &V) -> &V {
    while n["type"] == "sequence" && n["items"].as_array().is_some_and(|a| a.len() == 1) {
        n = &n["items"][0]
    }
    n
}
fn row(n: &V, outer: Option<u32>) -> Result<Row> {
    let n = unwrap(n);
    let mut steps = vec![];
    let mut delay = 0;
    let mut mode = Mode::Once;
    let mut gap = outer;
    if n["forever"] == true {
        if outer.is_some() {
            return Err("无法迁移多层持续循环".into());
        }
        match n["type"].as_str() {
            Some("hold") => {
                let mut hold = n.clone();
                hold["forever"] = false.into();
                flat(&hold, &mut steps, &mut delay, &mut 8192)?;
                mode = Mode::Hold
            }
            Some("repeat") => {
                gap = Some(number(&n["gap_ms"])?);
                flat(&n["body"], &mut steps, &mut delay, &mut 8192)?
            }
            _ => return Err("持续动作类型无效".into()),
        }
    } else {
        flat(n, &mut steps, &mut delay, &mut 8192)?
    }
    if gap.is_some() {
        mode = Mode::Repeat
    }
    if delay > 0 {
        steps.insert(0, Step::wait(delay));
    }
    let mut r = Row {
        mode,
        steps,
        period: 100,
    };
    if let Some(g) = gap {
        r.period = (r.duration() + r.steps.last().map_or(0, |s| s.gap) as u64 + g as u64)
            .try_into()
            .map_err(|_| "循环周期过长")?
    }
    r.check()?;
    Ok(r)
}
pub fn import(raw: &str) -> Result<Desk> {
    let v: V = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    if v["schema_version"] != 4 {
        return Err("仅支持第 4 版方案工作区".into());
    }
    let mut d = Desk {
        active: usize::MAX,
        window_lock: 0,
        plans: vec![],
        overlay: v["overlay_enabled"] == true,
        opacity: (v["overlay_opacity"].as_f64().unwrap_or(0.85) * 100.).round() as u8,
        record: vk(&v["recording_trigger"])?,
        emergency: vk(&v["emergency_trigger"])?,
        limit: number(&v["recording_max_seconds"])?,
        ..Desk::default()
    };
    for p in v["profiles"].as_array().ok_or("没有方案")? {
        if p["id"] == v["active_profile_id"] {
            d.active = d.plans.len()
        }
        let mut plan = Plan {
            name: text(&p["name"])?,
            process: text(&p["process_name"])?,
            title: text(&p["window_title_contains"])?,
            binds: vec![],
        };
        for m in p["macros"].as_array().ok_or("快捷键列表无效")? {
            if m["graph"]["version"] != 2 {
                return Err("无法识别旧图格式".into());
            }
            let root = unwrap(&m["graph"]["root"]);
            if root["type"] == "sequence"
                && root["items"].as_array().is_none_or(Vec::is_empty)
                && m["trigger"] == "none"
            {
                continue;
            }
            let outer = if m["loop"] == true {
                Some(number(&m["loop_wait_ms"])?)
            } else {
                None
            };
            let mut rows = vec![];
            if root["type"] == "parallel" {
                if outer.is_some() {
                    return Err("不支持并行动作外的整组重复".into());
                }
                for n in root["branches"].as_array().ok_or("并行动作缺失")? {
                    rows.push(row(n, None)?)
                }
            } else {
                rows.push(row(root, outer)?)
            }
            plan.binds.push(Bind {
                track: vec![],
                mute_track: false,
                loop_all: false,
                loop_gap_ms: 0,
                name: text(&m["name"])?,
                hot: vk(&m["trigger"])?,
                on: m["enabled"] == true,
                rows,
            });
        }
        d.plans.push(plan)
    }
    d.assign_legacy_lock();
    d.validate()?;
    Ok(d)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn timing_and_invalid_shapes() {
        let v = json!({"type":"repeat","forever":true,"gap_ms":984,"body":{"type":"sequence","items":[{"type":"tap","action":{"key":"2","duration_ms":1}},{"type":"wait","wait_ms":14},{"type":"tap","action":{"key":"left","duration_ms":1}}]}});
        let r = row(&v, None).unwrap();
        assert_eq!((r.period, r.duration(), r.steps[0].gap), (1000, 16, 14));
        assert!(row(&v, Some(100)).is_err());
        assert!(row(&json!({"type":"move"}), None).is_err());
        assert!(
            row(
                &json!({"type":"tap","action":{"key":"1","x":5,"duration_ms":1}}),
                None
            )
            .is_err()
        );
    }
    #[test]
    fn repeated_wait() {
        let r=row(&json!({"type":"sequence","items":[{"type":"wait","wait_ms":5},{"type":"tap","action":{"key":"a","duration_ms":4}},{"type":"wait","wait_ms":1}]}),Some(90)).unwrap();
        assert_eq!((r.steps[0].clone(), r.period), (Step::wait(5), 100));
    }
}
