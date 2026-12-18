//! `regions.nature`: the living systems of each bioregion as six stocks, and the collected cases played on them.
//!
//! Written 2026-12-18 (Anselm: "lets try do our best to wire the pins in"). The regions family had people, farmland
//! and food per place and nothing for what the place itself is made of, so a bioregion's condition could only be
//! its people's. This module keeps, per bioregion, how intact six things are, each from 0 to 1: soil, water
//! (rivers, lakes and aquifers), forest, sea (fisheries, reefs, coasts and the life of fresh waters), wildlife, and
//! clean (freedom from local poisoning). A seventh is read from the farms: the share of the land not under crops.
//!
//! What draws a stock down is a case: one card of `data/events/human-impacts.toml`, placed in the bioregion its
//! point falls in (`cases.csv` in the record folder, made by the hub's build script). A case has a start, a
//! number of years to run its course and the share of the bioregion's stock that is gone when it has. Every one
//! of those numbers is a guess made from memory. A stock with no case running on it recovers slowly at a guessed
//! rate. A case can be switched off, or its lever pulled from a year, after which its pressure fades.
//!
//! What it feeds back: the harvest. `regions.farms` scales each state's harvest by soil times (1 - water_weight
//! times the water lost) over its cropland. Forest, sea, wildlife and clean change the health figure and nothing
//! else: the model has no fishery to feed anyone and no rain that a forest makes.
//!
//! What it cannot do. A bioregion with no case is undamaged here, which is false: there is no general rule for
//! water drawn, forest cut or fish taken, because the model holds no map of rivers, forests or catches. Cases
//! driven by warming are not played, because this family has no climate. The health figure is an arrangement
//! (half the worst of the seven, half their mean), not a measured index.
use crate::limits::Steps;
use crate::regions::{folder_of, read_csv, round4, write, Ground};
use esim_kernel::describe::Describe;
use esim_kernel::manifest::{param_f64, param_str};
use esim_kernel::{Ctx, Event, Module};
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const STOCKS: [&str; 6] = ["soil", "water", "forest", "sea", "wildlife", "clean"];
const RECOVER: [f64; 6] = [0.002, 0.01, 0.01, 0.02, 0.01, 0.02];
const LOST_WORDS: [&str; 6] = ["of its soil's worth", "of its water", "of its forest", "of the life of its waters", "of its wildlife", "of its freedom from poison"];

#[derive(Serialize, Deserialize, Clone)]
struct Case { id: String, title: String, action: String, lever: String, bioregion: usize, stock: usize, from: f64, years: f64, loss: f64, done: f64, begun: bool, ended: bool, lever_at: f64, said_lever: bool }

#[derive(Serialize, Deserialize)]
pub struct Nature {
    name: String, steps: Steps, ground: Ground, cases: Vec<Case>, stock: Vec<Vec<f64>>, unfarmed: Vec<f64>, area: Vec<f64>, people: Vec<f64>,
    recover: Vec<f64>, water_weight: f64, lever_years: f64, feedback: bool, said_half: Vec<Vec<bool>>, started: bool,
}

fn list(p: &toml::Value, key: &str) -> Vec<String> {
    p.get(key).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}
fn cards_file(p: &toml::Value) -> String { param_str(p, "cards", "human-impacts.toml").to_string() }

impl Nature {
    pub fn new(name: &str, p: &toml::Value) -> Result<Nature, String> {
        let folder = folder_of(p);
        let ground = Ground::load(&folder)?;
        let nb = ground.bioregions.len();
        let mut stock: Vec<Vec<f64>> = vec![vec![1.0; nb]; STOCKS.len()];
        let mut cases = Vec::new();
        if param_str(p, "cases", "on") != "off" {
            let path = esim_registry::paths::event(&cards_file(p));
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let cards: toml::Value = text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
            let placed = read_csv(&folder, "cases.csv")?;
            let (off, levers, lever_year) = (list(p, "off"), list(p, "levers"), param_f64(p, "lever_year", 4000.0));
            for c in cards.get("card").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                let text_of = |k: &str| c.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                let num = |k: &str| c.get(k).and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)));
                let id = text_of("id");
                let Some(s) = STOCKS.iter().position(|m| *m == text_of("mechanism")) else { continue };
                let (Some(from), Some(years), Some(loss)) = (num("from"), num("years"), num("loss")) else { continue };
                let Some(b) = placed.iter().find(|r| r["id"] == id).and_then(|r| r["bioregion"].trim().parse::<i64>().ok()).and_then(|b| ground.bioregions.iter().position(|x| *x == b)) else { continue };
                if off.contains(&id) { continue; }
                if let Some(w) = num("worn_before") { stock[s][b] = stock[s][b].min(w); }
                let lever_at = levers.iter().find_map(|l| l.split_once(':').filter(|(i, _)| *i == id).and_then(|(_, y)| y.parse::<f64>().ok())).unwrap_or(lever_year);
                cases.push(Case { id, title: text_of("title"), action: text_of("action"), lever: text_of("lever"), bioregion: b, stock: s, from, years: years.max(1.0), loss, done: 0.0, begun: false, ended: false, lever_at, said_lever: false });
            }
        }
        let mut area = vec![0.0; nb]; let mut people = vec![0.0; nb];
        for x in &ground.pieces { area[x.bioregion] += x.area_ha; people[x.bioregion] += x.people_2020; }
        let recover = STOCKS.iter().zip(RECOVER).map(|(k, d)| param_f64(p, &format!("recover_{k}"), d)).collect();
        Ok(Nature { name: name.into(), steps: Steps::new(p, 1), cases, stock, unfarmed: vec![1.0; nb], area, people, recover,
            water_weight: param_f64(p, "water_weight", 0.4), lever_years: param_f64(p, "lever_years", 10.0),
            feedback: param_str(p, "feedback", "on") != "off", said_half: vec![vec![false; nb]; STOCKS.len()], started: false, ground })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        let mut d = Describe::new("regions.nature", name, "The living systems of each bioregion as six stocks, each from 0 (gone) to 1 (intact): soil, water, forest, the life of its seas and fresh waters, wildlife, and freedom from local poisoning. What draws them down is a list of cases, each one thing people did or are doing at a place, with a start, a duration and a size that are guesses. The harvest of a bioregion's cropland falls with its soil and its water.")
            .priority(1).dt("dt_years")
            .param("folder", folder_of(p), "", "the record folder with the bioregions, the pieces and cases.csv, which places each case in a bioregion")
            .param("dt_years", param_f64(p, "dt_years", 0.5), "yr", "the step")
            .param("cards", cards_file(p), "", "the cases, in data/events: every row recalled and unchecked, and each case's mechanism, start, duration and loss a guess")
            .param("cases", param_str(p, "cases", "on"), "", "off plays no case: the world as the model would have it had none of them happened")
            .param("lever_year", param_f64(p, "lever_year", 4000.0), "yr", "the year every case's lever is pulled (its pressure then fades over lever_years); 4000 means never")
            .param("lever_years", param_f64(p, "lever_years", 10.0), "yr", "how long a case's pressure takes to fade once its lever is pulled; a guess")
            .param("water_weight", param_f64(p, "water_weight", 0.4), "", "how much of a harvest depends on the bioregion's water: the harvest is scaled by soil·(1 − water_weight·(1 − water)); a guess")
            .param("feedback", param_str(p, "feedback", "on"), "", "off keeps the stocks but leaves the harvest alone")
            .subscribe("regions.land", "{ bioregion, cropland_ha }: for the share of each bioregion not under crops")
            .own("regions.nature", "table")
            .publish("regions.nature", "{ year, bioregion, health, yield_factor, unfarmed, soil, water, forest, sea, wildlife, clean, running } every 1 January: one value per bioregion in the order of bioregions.csv, and the ids of the cases then running")
            .publish("regions.cases", "{ cases: [{ id, bioregion, stock, from, years, loss, lever_at }] } once at the start: the cases this run plays and where")
            .publish("nature.crossing", "{ id, year, case, bioregion, sentence }: a case begins, a bioregion has lost half of a stock, a lever is pulled")
            .report("nature.health", "1").report("nature.health_where_people_live", "1").report("nature.cases_running", "count").report("nature.harvest_lost_share", "1")
            .view("chart", "the health of the land, mean over bioregions by area", "nature.health", "")
            .view("chart", "share of the harvest lost to worn soil and lost water", "nature.harvest_lost_share", "")
            .note("Every case's mechanism, start, duration and loss is a guess made from memory on 2026-12-18. The loss is the share of the whole bioregion's stock, so a case that ruins one valley of a large bioregion is a small number.")
            .note("A bioregion with no case is undamaged here. There is no general rule for water drawn, forest cut or fish taken, because the model holds no map of rivers, forests or catches. Cases driven by warming are not played: this family has no climate.")
            .note("Only soil and water reach people, through the harvest. Forest, sea, wildlife and clean move the health figure alone.")
            .note("Health is half the worst of the seven figures (the six stocks and the share of land not under crops) and half their mean: an arrangement, not a measured index.")
            .note("The table regions.nature has one row per bioregion: yield_factor, health.");
        for k in STOCKS { d = d.param(&format!("recover_{k}"), param_f64(p, &format!("recover_{k}"), RECOVER[STOCKS.iter().position(|x| *x == k).unwrap()]), "1/yr", "the rate at which this stock closes the gap to intact while no case draws on it; a guess"); }
        for k in list(p, "off") { d = d.note(&format!("Case switched off in this run: {k}.")); }
        for k in list(p, "levers") { d = d.note(&format!("Lever pulled in this run (case:year): {k}.")); }
        d
    }
    fn health(&self, b: usize) -> f64 {
        let all: Vec<f64> = self.stock.iter().map(|s| s[b]).chain(std::iter::once(self.unfarmed[b])).collect();
        0.5 * all.iter().cloned().fold(1.0, f64::min) + 0.5 * all.iter().sum::<f64>() / all.len() as f64
    }
    fn yield_factor(&self, b: usize) -> f64 { if self.feedback { self.stock[0][b] * (1.0 - self.water_weight * (1.0 - self.stock[1][b])) } else { 1.0 } }
}

impl Module for Nature {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) {
        ctx.subscribe("regions.land");
        let list: Vec<_> = self.cases.iter().map(|c| json!({ "id": c.id, "bioregion": self.ground.bioregions[c.bioregion], "stock": STOCKS[c.stock], "from": c.from, "years": c.years, "loss": c.loss, "lever_at": c.lever_at })).collect();
        ctx.publish("regions.cases", json!({ "cases": list }));
        self.steps.start(ctx);
    }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "regions.land" => {
                if let Some(c) = ev.data["cropland_ha"].as_array() {
                    for (b, v) in c.iter().enumerate().take(self.unfarmed.len()) { self.unfarmed[b] = (1.0 - v.as_f64().unwrap_or(0.0) / self.area[b].max(1.0)).clamp(0.0, 1.0); }
                }
            }
            "tick" => {
                let (t, dt, nb) = (self.steps.years(), self.steps.dt, self.ground.bioregions.len());
                let y = t.floor() as i64;
                let mut pressed = vec![vec![false; nb]; STOCKS.len()];
                let mut running = Vec::new();
                for c in self.cases.iter_mut() {
                    if c.ended { continue; }
                    // a case that began before the run has done its share by the first step
                    let mut span = dt;
                    if !self.started && c.from < t { span += (t - c.from).min(c.years); }
                    if t < c.from { continue; }
                    let name = &self.ground.bioregion_names[c.bioregion];
                    if !c.begun {
                        c.begun = true;
                        if c.from >= t - dt { ctx.publish("nature.crossing", json!({ "id": format!("begins-{}", c.id), "year": y, "case": c.id, "bioregion": self.ground.bioregions[c.bioregion], "title": c.title, "sentence": format!("{y}: {} ({}). {}.", c.title, name, c.action), "confidence": "recalled" })); }
                    }
                    let fade = if t >= c.lever_at { (1.0 - (t - c.lever_at) / self.lever_years).max(0.0) } else { 1.0 };
                    if t >= c.lever_at && !c.said_lever && c.loss > 0.0 {
                        c.said_lever = true;
                        ctx.publish("nature.crossing", json!({ "id": format!("lever-{}", c.id), "year": y, "case": c.id, "bioregion": self.ground.bioregions[c.bioregion], "title": format!("A lever is pulled: {}", c.title), "sentence": format!("{y}: {} ({}): a different choice is made. {}.", c.title, name, c.lever), "confidence": "scenario" }));
                    }
                    let step = (c.loss / c.years * span * fade).clamp(-(c.loss.abs() - c.done.abs()).max(0.0), (c.loss.abs() - c.done.abs()).max(0.0));
                    c.done += step;
                    self.stock[c.stock][c.bioregion] = (self.stock[c.stock][c.bioregion] - step).clamp(0.02, 1.0);
                    if c.loss > 0.0 && fade > 0.0 { pressed[c.stock][c.bioregion] = true; }
                    if c.done.abs() >= c.loss.abs() - 1e-9 || fade <= 0.0 { c.ended = true; } else { running.push(c.id.clone()); }
                }
                self.started = true;
                for s in 0..STOCKS.len() {
                    for b in 0..nb {
                        if !pressed[s][b] { self.stock[s][b] += self.recover[s] * (1.0 - self.stock[s][b]) * dt; }
                        if self.stock[s][b] < 0.5 && !self.said_half[s][b] {
                            self.said_half[s][b] = true;
                            ctx.publish("nature.crossing", json!({ "id": format!("half-{}-{}", STOCKS[s], self.ground.bioregions[b]), "year": y, "bioregion": self.ground.bioregions[b], "title": format!("{} has lost half {}", self.ground.bioregion_names[b], LOST_WORDS[s]), "sentence": format!("{y}: {} has lost half {}.", self.ground.bioregion_names[b], LOST_WORDS[s]), "confidence": "model" }));
                        }
                    }
                }
                let factor: Vec<f64> = (0..nb).map(|b| self.yield_factor(b)).collect();
                let health: Vec<f64> = (0..nb).map(|b| self.health(b)).collect();
                write(ctx, "regions.nature", &[("yield_factor", &factor), ("health", &health)]);
                if self.steps.whole_year() {
                    let (area, people) = (self.area.iter().sum::<f64>().max(1.0), self.people.iter().sum::<f64>().max(1.0));
                    ctx.report("nature.health", "1", health.iter().zip(&self.area).map(|(h, a)| h * a).sum::<f64>() / area);
                    ctx.report("nature.health_where_people_live", "1", health.iter().zip(&self.people).map(|(h, a)| h * a).sum::<f64>() / people);
                    ctx.report("nature.cases_running", "count", running.len() as f64);
                    let crop: Vec<f64> = (0..nb).map(|b| (1.0 - self.unfarmed[b]) * self.area[b]).collect();
                    ctx.report("nature.harvest_lost_share", "1", if crop.iter().sum::<f64>() > 0.0 { 1.0 - crop.iter().zip(&factor).map(|(c, f)| c * f).sum::<f64>() / crop.iter().sum::<f64>() } else { 0.0 });
                    let mut data = json!({ "year": y, "bioregion": self.ground.bioregions, "health": round4(&health), "yield_factor": round4(&factor), "unfarmed": round4(&self.unfarmed), "running": running });
                    for (s, k) in STOCKS.iter().enumerate() { data[*k] = json!(round4(&self.stock[s])); }
                    ctx.publish("regions.nature", data);
                }
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}
