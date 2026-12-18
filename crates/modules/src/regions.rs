//! The world in states and bioregions: the limits family taken apart by place.
//! Anselm, 2026-12-18: "please move forward with a real geographic bioregional model. does feel like there
//! is some tension between bioregions and states; in that trade is typically on state boundaries - it may
//! require some careful thinking to bridge both models."
//!
//! The bridge is the piece: the part of one bioregion that lies inside one state. People live in pieces and
//! farmland is in pieces. A state is the sum of its pieces and holds what states hold: industry, services, and
//! the border across which food is traded. A bioregion is the sum of its pieces and holds what land holds:
//! farmland, and the land that could still be turned into farmland. So a state feeds and equips the people of
//! every bioregion it reaches into ("what states donate"), and a bioregion's land is worked by every state
//! that reaches into it.
//!
//! Four kinds, meeting only through shared tables and the bus, with the two world-wide stocks of the limits
//! family (`limits.resources`, `limits.pollution`) used unchanged: resources are bought on one world market and
//! the persistent pollution mixes.
//!   regions.states  industrial and service capital per state                       (step order 2)
//!   regions.farms   cropland and convertible land per piece, soil per state        (3)
//!   regions.trade   food across state borders, after each harvest                  (on the harvest)
//!   regions.people  people per state, shared among its pieces                      (5)
//!
//! What is computed and what is not. The forms are those of `limits.rs` (World3's, recalled), applied per state.
//! Three things were added when the World3 constants were found far behind the record: poorer states' industry catches up with the world's
//! (`catch_up`), medical knowledge spreads to states that could not have bought it (`health_spread`), and
//! industry cannot produce without people (`output_per_person_max`). Inside a state every piece shares the
//! state's food, services and death rate, so two bioregions differ by which states hold them and by what
//! happens to their land, and by nothing else. Nobody migrates. Only food is traded. Grazing land, cities,
//! forests cut for timber and the effect of climate on any of it are absent. The start in 1900 is each state's
//! recorded people and cropland; where the cropland lies inside a state is a proxy (see the record folder).
use crate::limits::{interp, Steps};
use esim_kernel::describe::Describe;
use esim_kernel::manifest::{param_f64, param_str};
use esim_kernel::{Ctx, Event, Module};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

// ------------------------------------------------------------------------------------------ the ground

#[derive(Serialize, Deserialize, Clone, Default)]
pub(crate) struct Piece { pub(crate) bioregion: usize, pub(crate) state: usize, pub(crate) people_2020: f64, pub(crate) area_ha: f64, pub(crate) farmable_ha: f64 }
/// The record folder's three tables: states at their start, bioregions, and the pieces that join them.
#[derive(Serialize, Deserialize, Clone, Default)]
pub(crate) struct Ground {
    pub(crate) states: Vec<String>, state_names: Vec<String>, people_1900: Vec<f64>, cropland_1900: Vec<f64>, income_1900: Vec<f64>,
    pub(crate) bioregions: Vec<i64>, pub(crate) bioregion_names: Vec<String>, pub(crate) pieces: Vec<Piece>,
}
fn split_csv(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    for c in line.chars() {
        match c { '"' => quoted = !quoted, ',' if !quoted => out.push(std::mem::take(&mut cur)), _ => cur.push(c) }
    }
    out.push(cur);
    out
}
pub(crate) fn read_csv(folder: &str, file: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let path = esim_registry::paths::event(folder).join(file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let head = split_csv(lines.next().ok_or(format!("{}: empty", path.display()))?);
    Ok(lines.map(|l| head.iter().cloned().zip(split_csv(l)).collect()).collect())
}
impl Ground {
    pub(crate) fn load(folder: &str) -> Result<Ground, String> {
        let num = |r: &BTreeMap<String, String>, k: &str| r.get(k).and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(0.0);
        let mut g = Ground::default();
        for r in read_csv(folder, "states.csv")? {
            g.states.push(r["state"].clone()); g.state_names.push(r["name"].clone());
            g.people_1900.push(num(&r, "people_1900")); g.cropland_1900.push(num(&r, "cropland_1900_ha")); g.income_1900.push(num(&r, "income_1900").max(1.0));
        }
        for r in read_csv(folder, "bioregions.csv")? { g.bioregions.push(num(&r, "id") as i64); g.bioregion_names.push(r["name"].clone()); }
        for r in read_csv(folder, "pieces.csv")? {
            let (Some(state), Some(bioregion)) = (g.states.iter().position(|s| *s == r["state"]), g.bioregions.iter().position(|b| *b == num(&r, "bioregion") as i64)) else { continue };
            g.pieces.push(Piece { bioregion, state, people_2020: num(&r, "people_2020"), area_ha: num(&r, "area_km2") * 100.0, farmable_ha: num(&r, "farmable_ha") });
        }
        if g.states.is_empty() || g.pieces.is_empty() { return Err(format!("{folder}: no states or no pieces")); }
        Ok(g)
    }
    fn by_state(&self, per_piece: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.states.len()];
        for (p, v) in self.pieces.iter().zip(per_piece) { out[p.state] += v; }
        out
    }
    pub(crate) fn by_bioregion(&self, per_piece: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.bioregions.len()];
        for (p, v) in self.pieces.iter().zip(per_piece) { out[p.bioregion] += v; }
        out
    }
    /// each piece's share of its state's people, by where people lived in 2020
    fn shares(&self) -> Vec<f64> {
        let total = self.by_state(&self.pieces.iter().map(|p| p.people_2020).collect::<Vec<_>>());
        self.pieces.iter().map(|p| if total[p.state] > 0.0 { p.people_2020 / total[p.state] } else { 0.0 }).collect()
    }
}
pub(crate) fn folder_of(p: &toml::Value) -> String { param_str(p, "folder", "bioregions").to_string() }
fn column(ctx: &Ctx, table: &str, name: &str, n: usize, default: f64) -> Vec<f64> {
    ctx.world_table(table).and_then(|t| t.column(name)).filter(|c| c.len() == n).map(|c| c.to_vec()).unwrap_or_else(|| vec![default; n])
}
pub(crate) fn write(ctx: &mut Ctx, table: &str, cols: &[(&str, &[f64])]) {
    ctx.world_table_write(table, cols.iter().map(|(k, v)| (k.to_string(), v.to_vec())).collect(), vec![]);
}
pub(crate) fn round4(v: &[f64]) -> Vec<f64> { v.iter().map(|x| if *x == 0.0 || !x.is_finite() { 0.0 } else { let m = 10f64.powi(3 - x.abs().log10().floor() as i32); (x * m).round() / m }).collect() }
const FOLDER_NOTE: &str = "the record folder with states.csv, bioregions.csv and pieces.csv; give every regions module the same one";
const DT_NOTE: &str = "the step of the whole family; give every limits and regions module the same value";

// ------------------------------------------------------------------------------------------ states

/// `regions.states`: each state's industrial and service capital.
#[derive(Serialize, Deserialize)]
pub struct States {
    name: String, steps: Steps, ground: Ground, industrial: Vec<f64>, service: Vec<f64>,
    world_industrial: f64, world_service: f64, income_exp: f64, output_ratio: f64, life_industrial: f64, life_service: f64, consumption: f64,
    want_a: f64, want_b: f64, want_floor: f64, want_gain: f64, want_scale: f64, catch_up: f64, per_person_max: f64,
    share_to_resources: f64, peak: f64, said_peak: bool,
}
impl States {
    pub fn new(name: &str, p: &toml::Value) -> Result<States, String> {
        let ground = Ground::load(&folder_of(p))?;
        let mut s = States { name: name.into(), steps: Steps::new(p, 2), ground, industrial: vec![], service: vec![],
            world_industrial: param_f64(p, "industrial", 2.1e11), world_service: param_f64(p, "service", 1.44e11), income_exp: param_f64(p, "income_exp", 1.524),
            output_ratio: param_f64(p, "output_ratio", 3.0), life_industrial: param_f64(p, "life_industrial", 18.28), life_service: param_f64(p, "life_service", 20.0),
            consumption: param_f64(p, "consumption", 0.43), want_a: param_f64(p, "want_a", 2.931), want_b: param_f64(p, "want_b", 0.8928),
            want_floor: param_f64(p, "want_floor", 230.0), want_gain: param_f64(p, "want_gain", 3007.0), want_scale: param_f64(p, "want_scale", 2113.0),
            catch_up: param_f64(p, "catch_up", 1.803e-5), per_person_max: param_f64(p, "output_per_person_max", 5000.0), share_to_resources: 0.05, peak: 0.0, said_peak: false };
        // the world's capital of 1900, shared out by each state's people and its income against the world's
        let g = &s.ground;
        let people: f64 = g.people_1900.iter().sum();
        let mean = g.people_1900.iter().zip(&g.income_1900).map(|(n, y)| n * y).sum::<f64>() / people;
        let wi: Vec<f64> = g.people_1900.iter().zip(&g.income_1900).map(|(n, y)| n * (y / mean).powf(s.income_exp)).collect();
        let ws: Vec<f64> = g.people_1900.iter().zip(&g.income_1900).map(|(n, y)| n * y / mean).collect();
        s.industrial = wi.iter().map(|w| s.world_industrial * w / wi.iter().sum::<f64>()).collect();
        s.service = ws.iter().map(|w| s.world_service * w / ws.iter().sum::<f64>()).collect();
        Ok(s)
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("regions.states", name, "Each state's industry and services. A state is the sum of the pieces of bioregions inside its borders; it holds industrial capital that makes goods and wears out, and service capital that buys health and schooling. Its output is divided as in the limits family: a share to getting resources (one world price for every state), a share to farming that grows when its people are short of food, a share to services, a fixed share consumed, and the rest reinvested.")
            .priority(2).dt("dt_years")
            .param("folder", folder_of(p), "", FOLDER_NOTE).param("dt_years", param_f64(p, "dt_years", 0.5), "yr", DT_NOTE)
            .param("industrial", param_f64(p, "industrial", 2.1e11), "$", "the world's industrial capital at the start (World3's 1900 figure), shared among states")
            .param("service", param_f64(p, "service", 1.44e11), "$", "the world's service capital at the start (World3)")
            .param("income_exp", param_f64(p, "income_exp", 1.524), "", "fitted to the record: a state's share of the world's industry at the start is its people times (its income per person over the world's) to this power. Income in 1900 is the Maddison Project's figure, carried back or borrowed from neighbours where it has none (states.csv says which)")
            .param("catch_up", param_f64(p, "catch_up", 1.803e-5), "1/yr", "fitted to the record: a state whose output per person is below the world's gains industrial capital at this rate times the natural logarithm of the ratio. It stands for technology and investment crossing borders, which the model otherwise lacks. The fit put it near zero: the record of people and lives did not ask for it")
            .param("output_per_person_max", param_f64(p, "output_per_person_max", 5000.0), "$/person/yr", "industry cannot make more than this per person however much capital there is: a stand-in for labour, which the model lacks. A judgement, eight times the world's 2020 figure in this model")
            .param("output_ratio", param_f64(p, "output_ratio", 3.0), "yr", "dollars of industrial capital per dollar of yearly output (World3)")
            .param("life_industrial", param_f64(p, "life_industrial", 18.28), "yr", "average life of industrial capital (World3 has 14; fitted to the record)")
            .param("life_service", param_f64(p, "life_service", 20.0), "yr", "average life of service capital (World3)")
            .param("consumption", param_f64(p, "consumption", 0.43), "", "share of industrial output consumed (World3)")
            .param("want_a", param_f64(p, "want_a", 2.931), "", "services wanted per person are want_a times output per person to the power want_b (the limits family's fit)")
            .param("want_b", param_f64(p, "want_b", 0.8928), "", "see want_a")
            .param("want_floor", param_f64(p, "want_floor", 230.0), "kg/person/yr", "food wanted per person is want_floor + want_gain·(1 − exp(−output per person / want_scale))")
            .param("want_gain", param_f64(p, "want_gain", 3007.0), "kg/person/yr", "see want_floor").param("want_scale", param_f64(p, "want_scale", 2113.0), "$/person/yr", "see want_floor")
            .subscribe("limits.resources", "{ capital_share }")
            .read("regions.people", "table", false, "people per state").read("regions.food", "table", false, "food per person per state, after trade")
            .own("regions.economy", "table")
            .publish("limits.capital", "{ output, output_per_person, services_per_person } every step: the world's totals, for the world's resources and pollution")
            .publish("limits.crossing", "{ id, year, sentence } once, when the world's output per person has peaked")
            .report("regions.industrial_output_per_person", "$/person/yr").report("regions.richest_tenth_output_per_person", "$/person/yr").report("regions.poorest_half_output_per_person", "$/person/yr")
            .view("chart", "goods made per person, the world", "regions.industrial_output_per_person", "")
            .note("The table regions.economy has one row per state in the order of states.csv: output, output_per_person, services_per_person, farm_inputs (the output it gives to farming) and wanted_food (per person).")
            .note("Only food crosses a border in this model. Goods, capital and people do not, except through catch_up.")
    }
}
impl Module for States {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) { ctx.subscribe("limits.resources"); self.steps.start(ctx); }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "limits.resources" => { if let Some(v) = ev.data["capital_share"].as_f64() { self.share_to_resources = v; } }
            "tick" => {
                let (t, dt, n) = (self.steps.years(), self.steps.dt, self.ground.states.len());
                let people = column(ctx, "regions.people", "people", n, 0.0);
                let people = if people.iter().sum::<f64>() > 0.0 { people } else { self.ground.people_1900.clone() };
                let food = column(ctx, "regions.food", "per_person", n, 270.0);
                let (mut output, mut per_person, mut services, mut inputs, mut wanted_food) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
                for i in 0..n {
                    let np = people[i].max(1.0);
                    output[i] = (self.industrial[i] * (1.0 - self.share_to_resources) / self.output_ratio).min(np * self.per_person_max);
                    per_person[i] = output[i] / np; services[i] = self.service[i] / np;
                    wanted_food[i] = self.want_floor + self.want_gain * (1.0 - (-per_person[i] / self.want_scale).exp());
                }
                let world_people: f64 = people.iter().sum();
                let world = output.iter().sum::<f64>() / world_people;
                for i in 0..n {
                    let wanted = self.want_a * per_person[i].max(1e-9).powf(self.want_b);
                    let to_services = interp(services[i] / wanted, &[0.0, 0.5, 1.0, 1.5, 2.0], &[0.3, 0.2, 0.1, 0.05, 0.0]);
                    let to_farming = interp(food[i] / wanted_food[i], &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5], &[0.4, 0.2, 0.1, 0.025, 0.0, 0.0]);
                    inputs[i] = output[i] * to_farming;
                    let invested = (1.0 - to_farming - to_services - self.consumption).max(0.0);
                    let gain = self.catch_up * self.industrial[i] * (world.max(1e-9) / per_person[i].max(1e-9)).ln().max(0.0);
                    self.industrial[i] += (output[i] * invested - self.industrial[i] / self.life_industrial + gain) * dt;
                    self.service[i] += (output[i] * to_services - self.service[i] / self.life_service) * dt;
                }
                write(ctx, "regions.economy", &[("output", &output), ("output_per_person", &per_person), ("services_per_person", &services), ("farm_inputs", &inputs), ("wanted_food", &wanted_food)]);
                let world_services = self.service.iter().sum::<f64>() / world_people;
                ctx.publish("limits.capital", json!({ "output": output.iter().sum::<f64>(), "output_per_person": world, "services_per_person": world_services }));
                if self.steps.whole_year() {
                    ctx.report("regions.industrial_output_per_person", "$/person/yr", world);
                    // the richest tenth and the poorest half of people, by their state's output per person
                    let mut order: Vec<usize> = (0..n).collect();
                    order.sort_by(|a, b| per_person[*a].partial_cmp(&per_person[*b]).unwrap());
                    let (mut seen, mut low, mut low_n, mut high, mut high_n) = (0.0, 0.0, 0.0, 0.0, 0.0);
                    for i in order {
                        let (a, b) = (seen, seen + people[i]); seen = b;
                        let in_low = (b.min(0.5 * world_people) - a).max(0.0); let in_high = (b - a.max(0.9 * world_people)).max(0.0);
                        low += per_person[i] * in_low; low_n += in_low; high += per_person[i] * in_high; high_n += in_high;
                    }
                    ctx.report("regions.poorest_half_output_per_person", "$/person/yr", low / low_n.max(1.0));
                    ctx.report("regions.richest_tenth_output_per_person", "$/person/yr", high / high_n.max(1.0));
                }
                if world > self.peak { self.peak = world; }
                if !self.said_peak && t > self.steps.year0 as f64 + 20.0 && world < 0.9 * self.peak {
                    self.said_peak = true;
                    let y = t.floor() as i64;
                    ctx.publish("limits.crossing", json!({ "id": "output-peak", "year": y, "title": "Industrial output per person has peaked", "sentence": format!("{y}: across the world, goods made per person have fallen a tenth below their peak."), "confidence": "model" }));
                }
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}

// ------------------------------------------------------------------------------------------ farms

/// `regions.farms`: cropland and the land that could still be converted, piece by piece.
#[derive(Serialize, Deserialize)]
pub struct Farms {
    name: String, steps: Steps, ground: Ground, cropland: Vec<f64>, convertible: Vec<f64>, convertible0: Vec<f64>,
    fertility: Vec<f64>, fertility0: Vec<f64>, smoothed: Vec<f64>, started: bool,
    yield_a: f64, yield_b: f64, yield_max: f64, develop_share: f64, develop_exp: f64, develop_cost: f64, erosion_e: f64, land_life: f64,
    fertility_low: f64, fertility_high: f64, policy_year: f64, policy_yield: f64, protect_from: f64, protect_share: f64, pollution: f64,
}
impl Farms {
    pub fn new(name: &str, p: &toml::Value) -> Result<Farms, String> {
        let ground = Ground::load(&folder_of(p))?;
        // a state's cropland of 1900 is laid on its pieces by the square root of (people there now times land that could be farmed)
        let w: Vec<f64> = ground.pieces.iter().map(|x| (x.people_2020 * x.farmable_ha.max(1.0)).sqrt()).collect();
        let ws = ground.by_state(&w);
        let cropland: Vec<f64> = ground.pieces.iter().zip(&w).map(|(x, w)| if ws[x.state] > 0.0 { ground.cropland_1900[x.state] * w / ws[x.state] } else { 0.0 }).collect();
        let convertible: Vec<f64> = ground.pieces.iter().zip(&cropland).map(|(x, c)| (x.farmable_ha - c).max(0.0)).collect();
        let n = ground.states.len();
        Ok(Farms { name: name.into(), steps: Steps::new(p, 3), convertible0: ground.by_state(&convertible), ground, cropland, convertible,
            fertility: vec![600.0; n], fertility0: vec![600.0; n], smoothed: vec![0.0; n], started: false,
            yield_a: param_f64(p, "yield_a", 0.5147), yield_b: param_f64(p, "yield_b", 0.696), yield_max: param_f64(p, "yield_max", 10.0),
            develop_share: param_f64(p, "develop_share", 0.802), develop_exp: param_f64(p, "develop_exp", 3.096), develop_cost: param_f64(p, "develop_cost", 1000.0),
            erosion_e: param_f64(p, "erosion_e", 3.653e-7), land_life: param_f64(p, "land_life", 6000.0),
            fertility_low: param_f64(p, "fertility_low", 150.0), fertility_high: param_f64(p, "fertility_high", 2500.0),
            policy_year: param_f64(p, "policy_year", 4000.0), policy_yield: param_f64(p, "policy_yield", 1.0),
            protect_from: param_f64(p, "protect_from", 4000.0), protect_share: param_f64(p, "protect_share", 0.0), pollution: 0.18 })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("regions.farms", name, "Farmland, piece by piece. Each piece of a bioregion inside a state has cropland and land that could still be converted to cropland. A state spends what it gives to farming partly on converting more of its pieces' land, at a cost that rises as the land runs out, and partly on inputs that raise the yield of what it has. Soil fertility is the state's, is worn down by the world's pollution and recovers slowly. This is the model's land use: it is where a forest or a savanna becomes a field.")
            .priority(3).dt("dt_years")
            .param("folder", folder_of(p), "", FOLDER_NOTE).param("dt_years", param_f64(p, "dt_years", 0.5), "yr", DT_NOTE)
            .param("yield_a", param_f64(p, "yield_a", 0.5147), "", "yield is fertility times (1 + yield_a·(inputs per hectare)^yield_b); fitted to the record")
            .param("yield_b", param_f64(p, "yield_b", 0.696), "", "see yield_a (the limits family's fit)").param("yield_max", param_f64(p, "yield_max", 10.0), "", "the largest multiple inputs can give (World3)")
            .param("develop_share", param_f64(p, "develop_share", 0.802), "", "the share of farm spending that goes to converting land when all of a state's convertible land is left; it falls in proportion as the land is used (the limits family's fit)")
            .param("develop_exp", param_f64(p, "develop_exp", 3.096), "", "the cost of converting a hectare is develop_cost·(convertible at the start / convertible left)^develop_exp")
            .param("develop_cost", param_f64(p, "develop_cost", 1000.0), "$/ha", "see develop_exp")
            .param("erosion_e", param_f64(p, "erosion_e", 3.653e-7), "", "the life of cropland is land_life·1.2·exp(−erosion_e·yield / 600), never under 4 percent of it")
            .param("land_life", param_f64(p, "land_life", 6000.0), "yr", "the life of cropland at low yield (World3)")
            .param("fertility_low", param_f64(p, "fertility_low", 150.0), "kg/ha/yr", "the lowest soil fertility a state may be given at the start")
            .param("fertility_high", param_f64(p, "fertility_high", 2500.0), "kg/ha/yr", "the highest")
            .param("policy_year", param_f64(p, "policy_year", 4000.0), "yr", "the year policy_yield begins; 4000 means never")
            .param("policy_yield", param_f64(p, "policy_yield", 1.0), "", "multiplies every yield from policy_year")
            .param("protect_from", param_f64(p, "protect_from", 4000.0), "yr", "the year from which protect_share of what is still convertible in every piece is set aside for good; 4000 means never")
            .param("protect_share", param_f64(p, "protect_share", 0.0), "", "see protect_from")
            .subscribe("limits.pollution", "{ index }")
            .read("regions.economy", "table", true, "what each state gives to farming, and the food its people want").read("regions.people", "table", false, "people per state")
            .read("regions.nature", "table", false, "yield_factor per bioregion: the condition of its soil and water, when a regions.nature module stands before this one")
            .own("regions.harvest", "table")
            .publish("limits.food", "{ per_person, food, land_ha, yield_kg_ha, inputs_per_ha, share_of_output } every step: the world's totals, for the world's pollution")
            .publish("regions.harvested", "{ year, whole_year } every step, after the harvest table is written: the cue for trade")
            .publish("regions.land", "{ year, bioregion, cropland_ha, convertible_ha, converted_since_start_ha } every 1 January: one value per bioregion in the order of bioregions.csv")
            .report("regions.cropland", "ha").report("regions.convertible_land", "ha").report("regions.land_yield", "kg/ha/yr")
            .view("chart", "cropland, the world", "regions.cropland", "").view("chart", "land that could still become cropland", "regions.convertible_land", "")
            .note("At the start every state is assumed to feed itself at the level its income indicates, and its soil fertility is set to make that so (between fertility_low and fertility_high). A state with much cropland per person starts with poor soil in this model and one with little starts with rich soil, whatever the truth.")
            .note("Where a state's cropland of 1900 lies among its pieces is a proxy, not a map: the square root of the people there in 2020 times the land of the piece that its biome allows to be farmed. The share of each biome that can be farmed is a judgement listed in the record folder. A measured cropland map is the first missing input.")
            .note("Grazing land, cities, timber and fire are absent, so 'convertible land' overstates what is still wild. Climate does not move a biome or dry a forest here.")
            .note("The table regions.harvest has one row per state: food (kg a year), cropland (ha), inputs_per_ha.")
    }
}
impl Module for Farms {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) { ctx.subscribe("limits.pollution"); self.steps.start(ctx); }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "limits.pollution" => { if let Some(v) = ev.data["index"].as_f64() { self.pollution = v; } }
            "tick" => {
                let (t, dt, n) = (self.steps.years(), self.steps.dt, self.ground.states.len());
                let inputs = column(ctx, "regions.economy", "farm_inputs", n, 0.0);
                let wanted = column(ctx, "regions.economy", "wanted_food", n, 288.0);
                let people = column(ctx, "regions.people", "people", n, 0.0);
                let people = if people.iter().sum::<f64>() > 0.0 { people } else { self.ground.people_1900.clone() };
                if t >= self.protect_from && self.protect_share > 0.0 {
                    for c in self.convertible.iter_mut() { *c *= 1.0 - self.protect_share; }
                    self.protect_share = 0.0;
                }
                if !self.started { self.smoothed = inputs.clone(); } else { for i in 0..n { self.smoothed[i] += (inputs[i] - self.smoothed[i]) * dt / 2.0; } }
                let (left, land) = (self.ground.by_state(&self.convertible), self.ground.by_state(&self.cropland));
                let policy = if t >= self.policy_year { self.policy_yield } else { 1.0 };
                // the condition of each bioregion's soil and water, where regions.nature keeps it: a state's harvest is scaled by its cropland's
                let nature = column(ctx, "regions.nature", "yield_factor", self.ground.bioregions.len(), 1.0);
                let mut scaled = vec![0.0; n];
                for (k, x) in self.ground.pieces.iter().enumerate() { scaled[x.state] += self.cropland[k] * nature[x.bioregion]; }
                let degrade = interp(self.pollution, &[0.0, 10.0, 20.0, 30.0], &[0.0, 0.1, 0.3, 0.5]);
                let (mut developed, mut per_ha, mut food, mut life) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
                for i in 0..n {
                    let to_land = if self.convertible0[i] > 0.0 { self.develop_share * left[i] / self.convertible0[i].max(1.0) } else { 0.0 };
                    let cost = self.develop_cost * (self.convertible0[i].max(1.0) / left[i].max(1e4)).powf(self.develop_exp);
                    developed[i] = (self.smoothed[i] * to_land / cost).min(left[i] / dt);
                    per_ha[i] = self.smoothed[i] * (1.0 - to_land) / land[i].max(1.0);
                    let multiplier = (1.0 + self.yield_a * per_ha[i].powf(self.yield_b)).min(self.yield_max) * policy;
                    if !self.started {
                        let at_600 = 600.0 * multiplier * land[i] * 0.63;
                        self.fertility0[i] = (600.0 * wanted[i] * people[i] / at_600.max(1.0)).clamp(self.fertility_low, self.fertility_high);
                        self.fertility[i] = self.fertility0[i];
                    }
                    self.fertility[i] += ((self.fertility0[i] - self.fertility[i]) / 20.0 - self.fertility[i] * degrade) * dt;
                    let land_yield = self.fertility[i] * multiplier;
                    food[i] = land_yield * land[i] * 0.63 * if land[i] > 0.0 { scaled[i] / land[i] } else { 1.0 };
                    life[i] = self.land_life * (1.2 * (-self.erosion_e * land_yield / 600.0).exp()).max(0.04);
                }
                self.started = true;
                for (k, x) in self.ground.pieces.iter().enumerate() {
                    let d = if left[x.state] > 0.0 { developed[x.state] * self.convertible[k] / left[x.state] } else { 0.0 };
                    self.cropland[k] += (d - self.cropland[k] / life[x.state]) * dt;
                    self.convertible[k] = (self.convertible[k] - d * dt).max(0.0);
                }
                write(ctx, "regions.harvest", &[("food", &food), ("cropland", &land), ("inputs_per_ha", &per_ha)]);
                let (world_food, world_land, world_people) = (food.iter().sum::<f64>(), land.iter().sum::<f64>(), people.iter().sum::<f64>());
                let spread: f64 = per_ha.iter().zip(&land).map(|(a, b)| a * b).sum();
                ctx.publish("limits.food", json!({ "per_person": world_food / world_people, "food": world_food, "land_ha": world_land, "yield_kg_ha": world_food / (world_land * 0.63).max(1.0),
                    "inputs_per_ha": spread / world_land.max(1.0), "share_of_output": 0.0 }));
                let whole = self.steps.whole_year();
                if whole {
                    ctx.report("regions.cropland", "ha", world_land);
                    ctx.report("regions.convertible_land", "ha", left.iter().sum());
                    ctx.report("regions.land_yield", "kg/ha/yr", world_food / (world_land * 0.63).max(1.0));
                    let start: Vec<f64> = self.ground.pieces.iter().map(|x| x.farmable_ha).collect();
                    let (c, v, f) = (self.ground.by_bioregion(&self.cropland), self.ground.by_bioregion(&self.convertible), self.ground.by_bioregion(&start));
                    ctx.publish("regions.land", json!({ "year": t.round() as i64, "bioregion": self.ground.bioregions, "cropland_ha": round4(&c), "convertible_ha": round4(&v), "farmable_ha": round4(&f) }));
                }
                ctx.publish("regions.harvested", json!({ "year": t, "whole_year": whole }));
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}

// ------------------------------------------------------------------------------------------ trade

/// `regions.trade`: food across state borders, cleared after every harvest.
#[derive(Serialize, Deserialize)]
pub struct Trade { name: String, ground: Ground, open: f64, closed_from: f64, closed_open: f64 }
impl Trade {
    pub fn new(name: &str, p: &toml::Value) -> Result<Trade, String> {
        Ok(Trade { name: name.into(), ground: Ground::load(&folder_of(p))?, open: param_f64(p, "open", 1.0), closed_from: param_f64(p, "closed_from", 4000.0), closed_open: param_f64(p, "closed_open", 0.0) })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("regions.trade", name, "Food across borders. After each harvest a state that grew more than its people want offers the rest; a state that grew less bids for it. What is offered is shared among the bidders in proportion to their shortfall times their purchasing power, which is their output per person against the world's, so a poor state with a large shortfall can be outbid by a rich one with a small shortfall. Food is the only thing traded, there are no prices, stocks or transport, and a state never exports below what its own people want.")
            .priority(0).dt("on each harvest")
            .param("folder", folder_of(p), "", FOLDER_NOTE)
            .param("open", param_f64(p, "open", 1.0), "", "the share of every surplus that may cross a border; 0 is a world of states that each eat only what they grow")
            .param("closed_from", param_f64(p, "closed_from", 4000.0), "yr", "the year from which closed_open replaces open; 4000 means never")
            .param("closed_open", param_f64(p, "closed_open", 0.0), "", "see closed_from")
            .subscribe("regions.harvested", "{ year, whole_year }")
            .read("regions.harvest", "table", true, "food grown per state").read("regions.economy", "table", true, "output per person and food wanted per state").read("regions.people", "table", false, "people per state")
            .own("regions.food", "table")
            .report("regions.food_traded_share", "1").report("regions.food_unmet_share", "1")
            .view("chart", "share of the world's food that crosses a border", "regions.food_traded_share", "")
            .note("The table regions.food has one row per state: per_person (kg a year after trade), imported and exported (kg a year).")
            .note("The purchasing-power rule is this model's own and is not taken from a trade model or fitted to trade records.")
    }
}
impl Module for Trade {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) { ctx.subscribe("regions.harvested"); }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        if ev.topic != "regions.harvested" { return; }
        let n = self.ground.states.len();
        let t = ev.data["year"].as_f64().unwrap_or(0.0);
        let open = if t >= self.closed_from { self.closed_open } else { self.open };
        let food = column(ctx, "regions.harvest", "food", n, 0.0);
        let wanted = column(ctx, "regions.economy", "wanted_food", n, 288.0);
        let rich = column(ctx, "regions.economy", "output_per_person", n, 40.0);
        let people = column(ctx, "regions.people", "people", n, 0.0);
        let people = if people.iter().sum::<f64>() > 0.0 { people } else { self.ground.people_1900.clone() };
        let world_people: f64 = people.iter().sum();
        let world_rich = rich.iter().zip(&people).map(|(a, b)| a * b).sum::<f64>() / world_people;
        let surplus: Vec<f64> = (0..n).map(|i| (food[i] - wanted[i] * people[i]).max(0.0) * open).collect();
        let deficit: Vec<f64> = (0..n).map(|i| (wanted[i] * people[i] - food[i]).max(0.0)).collect();
        let offered: f64 = surplus.iter().sum();
        let mut imported = vec![0.0; n];
        for _ in 0..3 {
            let bids: Vec<f64> = (0..n).map(|i| (deficit[i] - imported[i]) * rich[i] / (rich[i] + world_rich).max(1e-9)).collect();
            let (all, left) = (bids.iter().sum::<f64>(), offered - imported.iter().sum::<f64>());
            if left <= 0.0 || all <= 0.0 { break; }
            for i in 0..n { imported[i] += (deficit[i] - imported[i]).min(left * bids[i] / all); }
        }
        let bought: f64 = imported.iter().sum();
        let exported: Vec<f64> = surplus.iter().map(|s| if offered > 0.0 { s * bought / offered } else { 0.0 }).collect();
        let per_person: Vec<f64> = (0..n).map(|i| (food[i] - exported[i] + imported[i]) / people[i].max(1.0)).collect();
        write(ctx, "regions.food", &[("per_person", &per_person), ("imported", &imported), ("exported", &exported)]);
        if ev.data["whole_year"].as_bool().unwrap_or(false) {
            ctx.report("regions.food_traded_share", "1", bought / food.iter().sum::<f64>().max(1.0));
            ctx.report("regions.food_unmet_share", "1", (deficit.iter().sum::<f64>() - bought) / wanted.iter().zip(&people).map(|(a, b)| a * b).sum::<f64>().max(1.0));
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}

// ------------------------------------------------------------------------------------------ people

/// `regions.people`: the people of each state, living in its pieces of bioregions.
#[derive(Serialize, Deserialize)]
pub struct People {
    name: String, steps: Steps, ground: Ground, shares: Vec<f64>, people: Vec<f64>,
    health: Vec<f64>, life_seen: Vec<f64>, slow: Vec<f64>, fast: Vec<f64>, control: Vec<f64>, started: bool,
    life_base: f64, life_factor: f64, death_a: f64, death_b: f64, birth_k: f64, subsistence: f64, health_change: f64,
    health_spread: f64, spread_from: f64, spread_years: f64, policy_year: f64, policy_births: f64, say_over: f64,
    pollution: f64, peak: f64, said_peak: bool, life_peak: Vec<f64>, said_life: Vec<bool>, said_hunger: Vec<bool>,
}
impl People {
    pub fn new(name: &str, p: &toml::Value) -> Result<People, String> {
        let ground = Ground::load(&folder_of(p))?;
        let n = ground.states.len();
        Ok(People { name: name.into(), steps: Steps::new(p, 5), shares: ground.shares(), people: ground.people_1900.clone(), ground,
            health: vec![0.0; n], life_seen: vec![28.0; n], slow: vec![0.0; n], fast: vec![0.0; n], control: vec![0.0; n], started: false,
            life_base: param_f64(p, "life_base", 28.0), life_factor: param_f64(p, "life_factor", 0.97), death_a: param_f64(p, "death_a", 1.552), death_b: param_f64(p, "death_b", 0.008356),
            birth_k: param_f64(p, "birth_k", 0.007719), subsistence: param_f64(p, "subsistence", 230.0), health_change: param_f64(p, "health_change", 1940.0),
            health_spread: param_f64(p, "health_spread", 0.2681), spread_from: param_f64(p, "spread_from", 1945.0), spread_years: param_f64(p, "spread_years", 40.0),
            policy_year: param_f64(p, "policy_year", 4000.0), policy_births: param_f64(p, "policy_births", 1.0), say_over: param_f64(p, "say_over", 5e7),
            pollution: 0.18, peak: 0.0, said_peak: false, life_peak: vec![0.0; n], said_life: vec![false; n], said_hunger: vec![false; n] })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("regions.people", name, "The people of each state, living in its pieces of bioregions. Births and deaths follow the limits family's forms, state by state: lives are longer with more food and more health services and shorter with pollution; families are smaller as income rises and as fewer children die. Every piece of a state shares the state's rates, so a bioregion's people are the sum over the states that hold it. Nobody moves between states or pieces.")
            .priority(5).dt("dt_years")
            .param("folder", folder_of(p), "", FOLDER_NOTE).param("dt_years", param_f64(p, "dt_years", 0.5), "yr", DT_NOTE)
            .param("life_base", param_f64(p, "life_base", 28.0), "yr", "life expectancy with subsistence food, no health services and no pollution (World3)")
            .param("life_factor", param_f64(p, "life_factor", 0.97), "", "fitted to the record")
            .param("death_a", param_f64(p, "death_a", 1.552), "", "fitted to the record: the death rate is (1/life)·max(death_a − death_b·life, 0.5)").param("death_b", param_f64(p, "death_b", 0.008356), "1/yr", "see death_a (the limits family's fit)")
            .param("birth_k", param_f64(p, "birth_k", 0.007719), "", "fitted to the record: births per person a year for each child of total fertility")
            .param("subsistence", param_f64(p, "subsistence", 230.0), "kg/person/yr", "the food a person needs (World3)")
            .param("health_change", param_f64(p, "health_change", 1940.0), "yr", "the year the health-services table changes to its modern form (World3)")
            .param("health_spread", param_f64(p, "health_spread", 0.2681), "", "fitted to the record: from spread_from, every state has at least this share of the best-served large state's health services, reached over spread_years. It stands for vaccines, antibiotics and sanitation knowledge reaching people whose own services could not have bought them")
            .param("spread_from", param_f64(p, "spread_from", 1945.0), "yr", "see health_spread (a judgement)").param("spread_years", param_f64(p, "spread_years", 40.0), "yr", "see health_spread (a judgement)")
            .param("policy_year", param_f64(p, "policy_year", 4000.0), "yr", "the year policy_births begins; 4000 means never").param("policy_births", param_f64(p, "policy_births", 1.0), "", "multiplies the family size wanted from policy_year")
            .param("say_over", param_f64(p, "say_over", 5e7), "people", "a state with more people than this at the start of the run or later gets a sentence when its food falls under the need or its lives shorten by ten years")
            .subscribe("limits.pollution", "{ index }")
            .read("regions.economy", "table", true, "output and services per person per state").read("regions.food", "table", false, "food per person per state, after trade")
            .own("regions.people", "table")
            .publish("limits.people", "{ people, life_expectancy, births, deaths } every step: the world's totals")
            .publish("regions.living", "{ year, bioregion, people, life_expectancy, food_per_person, state, state_people, state_life_expectancy, state_food_per_person, state_output_per_person } every 1 January: bioregions in the order of bioregions.csv, states in the order of states.csv")
            .publish("limits.crossing", "{ id, year, sentence }: the world's population peak, and for each large state the year its food falls under the need and the year its lives are ten years shorter than at their longest")
            .ledger("people", "individuals", 1.0)
            .report("regions.people", "people").report("regions.life_expectancy", "yr").report("regions.food_per_person", "kg/person/yr")
            .report("regions.people_short_of_food", "people").report("regions.life_expectancy_poorest_tenth", "yr").report("regions.life_expectancy_richest_tenth", "yr")
            .view_vs("people, the world", "regions.people", "record.people", "the model beside the count")
            .view_vs("life expectancy, the world", "regions.life_expectancy", "record.life_expectancy", "the people-weighted mean over states beside the record")
            .view("chart", "people living where there is less food than a person needs", "regions.people_short_of_food", "")
            .note("One stock of people per state, with no ages: a young population's momentum is missing, and the world's count runs about a fifth low by 2020.")
            .note("A piece's share of its state's people is fixed at where people lived in 2020 (WorldPop), for the whole run. Cities do not grow and nobody leaves failing land.")
    }
}
impl Module for People {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) {
        ctx.subscribe("limits.pollution");
        ctx.ledger("people", "individuals", 1.0);
        let world: f64 = self.people.iter().sum();
        ctx.declare_stock("people", "living", world);
        let life = vec![self.life_base; self.people.len()];
        write(ctx, "regions.people", &[("people", &self.people), ("life_expectancy", &life)]);
        ctx.publish("limits.people", json!({ "people": world }));
        self.steps.start(ctx);
    }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "limits.pollution" => { if let Some(v) = ev.data["index"].as_f64() { self.pollution = v; } }
            "tick" => {
                let (t, dt, n) = (self.steps.years(), self.steps.dt, self.people.len());
                let income = column(ctx, "regions.economy", "output_per_person", n, 41.5);
                let services = column(ctx, "regions.economy", "services_per_person", n, 90.0);
                let food = column(ctx, "regions.food", "per_person", n, 270.0);
                const TENS: [f64; 9] = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0];
                let from_pollution = interp(self.pollution, &[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0], &[1.0, 0.99, 0.97, 0.95, 0.90, 0.85, 0.75, 0.65, 0.55, 0.40, 0.20]);
                for i in 0..n {
                    let bought = interp(services[i], &[0.0, 250.0, 500.0, 750.0, 1000.0, 1250.0, 1500.0, 1750.0, 2000.0], &[0.0, 20.0, 50.0, 95.0, 140.0, 175.0, 200.0, 220.0, 230.0]);
                    if !self.started { self.health[i] = bought; self.slow[i] = income[i]; self.fast[i] = income[i]; } else { self.health[i] += (bought - self.health[i]) * dt / 20.0; }
                }
                let best = (0..n).filter(|i| self.people[*i] > 5e6).map(|i| self.health[i]).fold(0.0, f64::max);
                let floor = if self.health_spread > 0.0 && t >= self.spread_from { self.health_spread * ((t - self.spread_from) / self.spread_years.max(1e-9)).min(1.0) * best } else { 0.0 };
                let policy = if t >= self.policy_year { self.policy_births } else { 1.0 };
                let (mut life, mut births, mut deaths) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
                let hx = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0];
                for i in 0..n {
                    let from_food = interp(food[i] / self.subsistence, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0], &[0.0, 1.0, 1.2, 1.3, 1.35, 1.4]);
                    let health = self.health[i].max(floor);
                    let from_health = if t >= self.health_change { interp(health, &hx, &[1.0, 1.4, 1.6, 1.8, 1.95, 2.0]) } else { interp(health, &hx, &[1.0, 1.1, 1.4, 1.6, 1.7, 1.8]) };
                    life[i] = (self.life_base * from_food * from_health * from_pollution * self.life_factor).max(1.0);
                    let death_rate = (1.0 / life[i]) * (self.death_a - self.death_b * life[i]).max(0.5);
                    self.life_seen[i] += (life[i] - self.life_seen[i]) * dt / 20.0;
                    if self.started { self.slow[i] += (income[i] - self.slow[i]) * dt / 20.0; self.fast[i] += (income[i] - self.fast[i]) * dt / 3.0; }
                    let possible = 12.0 * interp(life[i], &TENS, &[0.0, 0.2, 0.4, 0.6, 0.8, 0.9, 1.0, 1.05, 1.1]);
                    let compensate = interp(self.life_seen[i], &TENS, &[3.0, 2.1, 1.6, 1.4, 1.3, 1.2, 1.1, 1.05, 1.0]);
                    let norm = interp(self.slow[i], &[0.0, 200.0, 400.0, 600.0, 800.0], &[1.25, 1.0, 0.9, 0.8, 0.75]);
                    let expectation = interp((income[i] - self.fast[i]) / self.fast[i].max(1e-9), &[-0.2, -0.1, 0.0, 0.1, 0.2], &[0.5, 0.6, 0.7, 0.85, 1.0]);
                    let wanted = 4.0 * norm * expectation * compensate * policy;
                    let need = possible / wanted.max(1e-9) - 1.0;
                    let spent = interp(need, &[0.0, 2.0, 4.0, 6.0, 8.0, 10.0], &[0.0, 0.005, 0.015, 0.025, 0.03, 0.035]) * services[i];
                    if !self.started { self.control[i] = spent; } else { self.control[i] += (spent - self.control[i]) * dt / 20.0; }
                    let effective = interp(self.control[i], &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0], &[0.75, 0.85, 0.9, 0.95, 0.98, 0.99, 1.0]);
                    let fertility = possible.min(possible * (1.0 - effective) + wanted * effective);
                    births[i] = fertility * self.people[i] * self.birth_k; deaths[i] = self.people[i] * death_rate;
                }
                self.started = true;
                let world: f64 = self.people.iter().sum();
                let world_life = life.iter().zip(&self.people).map(|(a, b)| a * b).sum::<f64>() / world;
                let y = t.floor() as i64;
                if self.steps.whole_year() {
                    ctx.report("regions.people", "people", world);
                    ctx.report("regions.life_expectancy", "yr", world_life);
                    ctx.report("regions.food_per_person", "kg/person/yr", food.iter().zip(&self.people).map(|(a, b)| a * b).sum::<f64>() / world);
                    ctx.report("regions.people_short_of_food", "people", (0..n).filter(|i| food[*i] < self.subsistence).map(|i| self.people[i]).sum::<f64>().round() + 0.0);
                    let mut order: Vec<usize> = (0..n).collect();
                    order.sort_by(|a, b| income[*a].partial_cmp(&income[*b]).unwrap());
                    let (mut seen, mut low, mut low_n, mut high, mut high_n) = (0.0, 0.0, 0.0, 0.0, 0.0);
                    for i in order {
                        let (a, b) = (seen, seen + self.people[i]); seen = b;
                        let in_low = (b.min(0.1 * world) - a).max(0.0); let in_high = (b - a.max(0.9 * world)).max(0.0);
                        low += life[i] * in_low; low_n += in_low; high += life[i] * in_high; high_n += in_high;
                    }
                    ctx.report("regions.life_expectancy_poorest_tenth", "yr", low / low_n.max(1.0));
                    ctx.report("regions.life_expectancy_richest_tenth", "yr", high / high_n.max(1.0));
                    let per_piece = |v: &[f64]| -> Vec<f64> { self.ground.pieces.iter().zip(&self.shares).map(|(x, s)| v[x.state] * self.people[x.state] * s).collect() };
                    let ones = vec![1.0; n];
                    let b_people = self.ground.by_bioregion(&per_piece(&ones));
                    let mean = |v: &[f64]| -> Vec<f64> { self.ground.by_bioregion(&per_piece(v)).iter().zip(&b_people).map(|(a, b)| if *b > 0.0 { a / b } else { 0.0 }).collect() };
                    ctx.publish("regions.living", json!({ "year": y, "bioregion": self.ground.bioregions, "people": round4(&b_people), "life_expectancy": round4(&mean(&life)), "food_per_person": round4(&mean(&food)),
                        "state": self.ground.states, "state_people": round4(&self.people), "state_life_expectancy": round4(&life), "state_food_per_person": round4(&food), "state_output_per_person": round4(&income) }));
                }
                if world > self.peak { self.peak = world; }
                if !self.said_peak && world < 0.98 * self.peak {
                    self.said_peak = true;
                    ctx.publish("limits.crossing", json!({ "id": "people-peak", "year": y, "title": "The population is falling", "sentence": format!("{y}: the world's population has fallen from its peak of {:.1} billion, because more people are dying each year than are born.", self.peak / 1e9), "confidence": "model" }));
                }
                for i in 0..n {
                    if life[i] > self.life_peak[i] { self.life_peak[i] = life[i]; }
                    if self.people[i] < self.say_over { continue; }
                    let (who, millions) = (&self.ground.state_names[i], self.people[i] / 1e6);
                    if !self.said_hunger[i] && t > self.steps.year0 as f64 + 1.0 && food[i] < self.subsistence {
                        self.said_hunger[i] = true;
                        ctx.publish("limits.crossing", json!({ "id": format!("hunger-{}", self.ground.states[i]), "year": y, "state": self.ground.states[i], "title": format!("{who}: less food than its people need"), "sentence": format!("{y}: {who}, with {millions:.0} million people, has less food per person than a person needs, after everything it could buy abroad."), "confidence": "model" }));
                    }
                    if !self.said_life[i] && life[i] < self.life_peak[i] - 10.0 {
                        self.said_life[i] = true;
                        ctx.publish("limits.crossing", json!({ "id": format!("life-{}", self.ground.states[i]), "year": y, "state": self.ground.states[i], "title": format!("{who}: lives ten years shorter"), "sentence": format!("{y}: in {who} a life is now {:.0} years, ten years shorter than at its longest ({:.0}).", life[i], self.life_peak[i]), "confidence": "model" }));
                    }
                }
                let (b, d) = (births.iter().sum::<f64>(), deaths.iter().sum::<f64>());
                ctx.transfer("people", "unborn", "living", b * dt);
                ctx.transfer("people", "living", "dead", d * dt);
                for i in 0..n { self.people[i] = (self.people[i] + (births[i] - deaths[i]) * dt).max(0.0); }
                ctx.declare_stock("people", "living", self.people.iter().sum());
                write(ctx, "regions.people", &[("people", &self.people), ("life_expectancy", &life)]);
                ctx.publish("limits.people", json!({ "people": self.people.iter().sum::<f64>(), "life_expectancy": world_life, "births": b, "deaths": d }));
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}
