#![windows_subsystem = "windows"]
mod engine;
mod import;
mod model;
mod overlay;
mod ui;
mod win;
use model::*;
use std::path::{Path, PathBuf};
fn run() -> Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    let has = |s: &str| args.iter().any(|a| a == s);
    let arg = |s: &str| args.windows(2).find(|a| a[0] == s).map(|a| a[1].as_str());
    let path = if let Some(s) = arg("--config") {
        PathBuf::from(s)
    } else {
        std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("desk.json")
    };
    if has("--quit-for-update") {
        return win::quit_for_update();
    }
    if has("--default") {
        if path.exists() {
            return Err("已存在配置，拒绝覆盖".into());
        }
        return Desk::starter().save(&path);
    }
    if let Some(source) = arg("--migrate") {
        if path.exists() {
            return Err("配置已存在，拒绝覆盖".into());
        }
        let d = import::import(&read(Path::new(source))?)?;
        d.save(&path)?;
        if Desk::read(&path)? != d {
            return Err("迁移复核失败".into());
        }
        return Ok(());
    }
    if !path.exists() && !has("--check") {
        Desk::starter().save(&path)?
    }
    let d = Desk::read(&path)?;
    if let Some(report) = arg("--check") {
        let mut e = engine::Engine::new(d.clone());
        e.focus(true);
        let mut events = vec![];
        if let Some(b) = d.current().binds.first() {
            e.trigger(b.hot, 0);
            let mut t = 0;
            loop {
                for event in e.output.drain(..) {
                    events.push(match event {
                        engine::Output::Key(k, down) => serde_json::json!([t, key(k), down]),
                        engine::Output::Move(p) => serde_json::json!([t, "move", p.x, p.y]),
                    });
                    if events.len() > 100000 {
                        return Err("模拟事件过多".into());
                    }
                }
                let Some(next) = e.next() else { break };
                if next >= 10000 {
                    break;
                }
                t = next;
                e.advance(t)
            }
            e.focus(false);
            if e.running() {
                return Err("失焦未停".into());
            }
        }
        let result = serde_json::json!({
            "plans": d.plans.len(), "bindings": d.current().binds.len(),
            "events": events, "released": e.output, "dry": true
        });
        return write(Path::new(report), &serde_json::to_vec(&result).unwrap());
    }
    if let Some(id) = arg("--editor") {
        return ui::open(
            path,
            d,
            id.parse().map_err(|_| "窗口参数错误")?,
            has("--dry-run"),
            arg("--screenshot").map(PathBuf::from),
        );
    }
    let bench = has("--bench");
    win::run(
        path,
        d,
        has("--dry-run") || bench,
        has("--tray") || bench,
        bench,
    )
}
fn main() {
    if let Err(s) = run() {
        if let Some(path) = std::env::var_os("D4HELPER_DIAGNOSTIC") {
            let _ = std::fs::write(path, s);
        } else {
            win::notice(&s)
        }
        std::process::exit(1)
    }
}
