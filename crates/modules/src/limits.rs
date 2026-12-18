//! A World3 analogue in five modules: resources, capital, agriculture, pollution and people.
//! Anselm, 2026-12-17: "lets speedrun a world3 analogue", after asking whether a model can be built
//! that produces the outcomes the "great simplification" writers predict, with some rigor.
//!
//! What this is. The world as one place, with the five stocks-and-loops of World3 (Meadows et al.,
//! The Limits to Growth, 1972; the model is documented in Dynamics of Growth in a Finite World, 1974):
//! people who need food and services; industrial capital that makes output and wears out; a finite
//! stock of non-renewable resources that takes more and more of that capital to extract as it runs
//! down; farmland whose yield is bought with industrial inputs and lost to erosion and pollution; and
//! a persistent pollution that appears decades after it is made and is absorbed more slowly the more
//! of it there is.
//!
//! What it is not. It is not World3. It has one population stock where World3 has four age groups, no
//! jobs sector, no urban land, and simpler land development. Its table functions are World3's as
//! recalled from the published model and NOT checked against the book; eighteen constants were then
//! fitted (least squares on the logarithms of ten series, every fifth year 1900 to 2100) so that the
//! analogue follows the standard run of pyworld3, an independent implementation used only as an
//! instrument. The fit's root-mean-square error is 6.4 percent, and the population, the worst of the ten, runs up to a tenth low because one stock has no age structure. So a run of the defaults shows that
//! this engine integrates the World3 family and reproduces its standard run closely; it adds no
//! evidence that the standard run is true. The record of what happened since 1970 is the test of that,
//! and `obs.table` puts it beside the run.
//!
//! The modules meet only on the bus. Each publishes its state every step and reads the others' latest;
//! within a step they speak in a fixed order (resources, capital, agriculture, pollution, people), so
//! each reads this step's values from those before it and last step's from those after.
use esim_kernel::describe::Describe;
use esim_kernel::manifest::{param_f64, param_str};
use esim_kernel::{Ctx, Event, Module, Time};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

pub(crate) fn interp(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    if x <= xs[0] { return ys[0]; }
    if x >= xs[xs.len() - 1] { return ys[ys.len() - 1]; }
    for i in 1..xs.len() {
        if x <= xs[i] { return ys[i - 1] + (ys[i] - ys[i - 1]) * (x - xs[i - 1]) / (xs[i] - xs[i - 1]); }
    }
    ys[ys.len() - 1]
}

fn year_start(y: i64) -> Time { Time::parse(&format!("{:04}-01-01", y)).unwrap() }
/// The instant of a fractional year: the first of January plus the fraction of that year's length.
fn instant(years: f64) -> Time {
    let y = years.floor() as i64;
    let (a, b) = (year_start(y), year_start(y + 1));
    Time::secs(a.0 + ((b.0 - a.0) as f64 * (years - y as f64)).round() as i64)
}
fn year_of(t: Time) -> i64 { t.to_iso()[0..4].parse().unwrap() }

/// The clock every module of the family keeps: step k is at year0 + k·dt.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Steps { pub(crate) year0: i64, pub(crate) dt: f64, k: i64, priority: i16 }
impl Steps {
    pub(crate) fn new(p: &toml::Value, priority: i16) -> Steps { Steps { year0: 0, dt: param_f64(p, "dt_years", 0.5), k: 0, priority } }
    pub(crate) fn start(&mut self, ctx: &mut Ctx) { self.year0 = year_of(ctx.now()); ctx.schedule_with_priority(esim_kernel::Duration::secs(0), self.priority, "tick", json!(null)); }
    pub(crate) fn years(&self) -> f64 { self.year0 as f64 + self.k as f64 * self.dt }
    pub(crate) fn whole_year(&self) -> bool { let t = self.years(); (t - t.round()).abs() < 1e-9 }
    pub(crate) fn next(&mut self, ctx: &mut Ctx) {
        self.k += 1;
        let at = instant(self.years());
        ctx.schedule_with_priority(at.since(ctx.now()), self.priority, "tick", json!(null));
    }
}
const DT_NOTE: &str = "the step of the whole family; give every limits module the same value";
fn policy_on(p_year: f64, t: f64) -> bool { t >= p_year }

// ---------------------------------------------------------------------------------------- resources

#[derive(Serialize, Deserialize)]
pub struct Resources {
    name: String, steps: Steps,
    initial: f64, left: f64, use_max: f64, use_scale: f64, use_exp: f64, policy_year: f64, policy_use: f64,
    renewable_from: f64, renewable_years: f64, renewable_max: f64, renewable_cost: f64,
    output_per_person: f64, people: f64, said_half: bool,
}
impl Resources {
    pub fn new(name: &str, p: &toml::Value) -> Result<Resources, String> {
        let initial = param_f64(p, "initial", 1e12);
        Ok(Resources { name: name.into(), steps: Steps::new(p, 1), initial, left: initial,
            use_max: param_f64(p, "use_max", 7.0), use_scale: param_f64(p, "use_scale", 768.7), use_exp: param_f64(p, "use_exp", 1.321),
            policy_year: param_f64(p, "policy_year", 4000.0), policy_use: param_f64(p, "policy_use", 1.0),
            renewable_from: param_f64(p, "renewable_from", 4000.0), renewable_years: param_f64(p, "renewable_years", 40.0), renewable_max: param_f64(p, "renewable_max", 0.0), renewable_cost: param_f64(p, "renewable_cost", 0.1),
            output_per_person: 41.5625, people: 1.6e9, said_half: false })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("limits.resources", name, "The world's non-renewable resources as one finite stock, in the abstract units of World3. Each person uses more the more industrial output there is per person, up to a ceiling. As the stock runs down, a growing share of industrial capital has to go to getting what is left (5 percent while more than half remains, rising to all of it near the end), and that share is what the capital module loses. Part of a World3 analogue: structure after Meadows et al. 1972, the depletion table recalled from the published model and unchecked, the use curve fitted to pyworld3's standard run.")
            .priority(1).dt("half a year by default (dt_years)")
            .param("dt_years", param_f64(p, "dt_years", 0.5), "yr", DT_NOTE)
            .param("initial", param_f64(p, "initial", 1e12), "resource units", "the stock in the first year; World3's standard run has 1e12, its second run doubles it")
            .param("use_max", param_f64(p, "use_max", 7.0), "units/person/yr", "the ceiling of use per person (World3's table tops out at 7)")
            .param("use_scale", param_f64(p, "use_scale", 768.7), "$/person/yr", "fitted: use per person is use_max·(1 − exp(−(output per person / use_scale)^use_exp))")
            .param("use_exp", param_f64(p, "use_exp", 1.321), "", "fitted")
            .param("policy_year", param_f64(p, "policy_year", 4000.0), "yr", "from this year the policy factor applies; 4000 means never")
            .param("policy_use", param_f64(p, "policy_use", 1.0), "", "resource use per unit of output is multiplied by this from policy_year (0.5: half the resources for the same output)")
            .param("renewable_from", param_f64(p, "renewable_from", 4000.0), "yr", "the year a renewable or recycled substitute begins to replace the finite stock; 4000 means never (World3 has no such thing)")
            .param("renewable_years", param_f64(p, "renewable_years", 40.0), "yr", "the years the substitute takes to reach renewable_max, on a straight line")
            .param("renewable_max", param_f64(p, "renewable_max", 0.0), "", "the largest share of resource use the substitute can meet")
            .param("renewable_cost", param_f64(p, "renewable_cost", 0.1), "", "the share of industrial capital it would take to meet all resource use from the substitute. This one number is the argument about net energy: at 0.05 the substitute is as cheap as the stock was when full, at 0.4 it costs what the stock costs when two thirds are gone")
            .subscribe("limits.capital", "{ output_per_person }").subscribe("limits.people", "{ people }")
            .publish("limits.resources", "{ fraction_left, capital_share, use_per_person, used } every step; use_per_person is what is drawn from the finite stock")
            .publish("limits.crossing", "{ id, year, sentence } once, when half of the stock is gone")
            .ledger("resources", "resource units", 1.0)
            .report("limits.resources_left", "1").report("limits.capital_share_to_resources", "1").report("limits.resource_use", "units/yr").report("limits.substitute_share", "1")
            .view("chart", "resources left", "limits.resources_left", "the fraction of the starting stock still in the ground")
            .view("chart", "share of industry spent getting resources", "limits.capital_share_to_resources", "the share of industrial capital that extraction takes; the mechanism by which depletion stops growth in this family of models")
            .note("One stock stands for every mineral and fuel; there is no substitution between resources and no recycling except through policy_use. Whether the real world's resources behave as one stock that gets steadily costlier is the contested assumption of the whole family.")
    }
}
impl Module for Resources {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) {
        ctx.subscribe("limits.capital"); ctx.subscribe("limits.people");
        ctx.ledger("resources", "resource units", 1.0);
        ctx.declare_stock("resources", "ground", self.left);
        self.steps.start(ctx);
    }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "limits.capital" => { if let Some(v) = ev.data["output_per_person"].as_f64() { self.output_per_person = v; } }
            "limits.people" => { if let Some(v) = ev.data["people"].as_f64() { self.people = v; } }
            "tick" => {
                let t = self.steps.years();
                let policy = if policy_on(self.policy_year, t) { self.policy_use } else { 1.0 };
                let per_person = self.use_max * (1.0 - (-(self.output_per_person / self.use_scale).powf(self.use_exp)).exp()) * policy;
                let substitute = if t >= self.renewable_from { self.renewable_max * ((t - self.renewable_from) / self.renewable_years.max(1e-9)).min(1.0) } else { 0.0 };
                let per_person = per_person * (1.0 - substitute);
                let used = (self.people * per_person * self.steps.dt).min(self.left);
                self.left -= used;
                ctx.transfer("resources", "ground", "used", used);
                ctx.declare_stock("resources", "ground", self.left);
                let frac = self.left / self.initial;
                let share = interp(frac, &[0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 1.0], &[1.0, 0.9, 0.7, 0.5, 0.2, 0.1, 0.05]) * (1.0 - substitute) + self.renewable_cost * substitute;
                ctx.publish("limits.resources", json!({ "fraction_left": frac, "capital_share": share, "use_per_person": per_person, "used": used / self.steps.dt }));
                if self.steps.whole_year() {
                    ctx.report("limits.resources_left", "1", frac);
                    ctx.report("limits.capital_share_to_resources", "1", share);
                    ctx.report("limits.resource_use", "units/yr", used / self.steps.dt);
                    ctx.report("limits.substitute_share", "1", substitute);
                }
                if !self.said_half && frac < 0.5 {
                    self.said_half = true;
                    let y = t.floor() as i64;
                    ctx.publish("limits.crossing", json!({ "id": "resources-half", "year": y, "title": "Half the resources are gone", "sentence": format!("{y}: half of the non-renewable resources the run started with have been used. From here, getting the rest takes a fast-growing share of industry."), "confidence": "model" }));
                }
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}

// ------------------------------------------------------------------------------------------ capital

#[derive(Serialize, Deserialize)]
pub struct Capital {
    name: String, steps: Steps,
    industrial: f64, service: f64, output_ratio: f64, life_industrial: f64, life_service: f64, service_ratio: f64, consumption: f64,
    want_a: f64, want_b: f64, policy_year: f64, policy_invest: f64,
    share_to_resources: f64, share_to_farming: f64, people: f64,
    peak: f64, falling: i64, said_peak: bool,
}
impl Capital {
    pub fn new(name: &str, p: &toml::Value) -> Result<Capital, String> {
        Ok(Capital { name: name.into(), steps: Steps::new(p, 2),
            industrial: param_f64(p, "industrial", 2.1e11), service: param_f64(p, "service", 1.44e11),
            output_ratio: param_f64(p, "output_ratio", 3.0), life_industrial: param_f64(p, "life_industrial", 14.13), life_service: param_f64(p, "life_service", 20.0),
            service_ratio: param_f64(p, "service_ratio", 1.0), consumption: param_f64(p, "consumption", 0.43),
            want_a: param_f64(p, "want_a", 2.931), want_b: param_f64(p, "want_b", 0.8928),
            policy_year: param_f64(p, "policy_year", 4000.0), policy_invest: param_f64(p, "policy_invest", 0.0),
            share_to_resources: 0.05, share_to_farming: 0.1, people: 1.6e9, peak: 0.0, falling: 0, said_peak: false })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("limits.capital", name, "Industrial and service capital, in World3's 1968 dollars. Industrial capital makes output in proportion to itself, less the share that resource extraction takes. The output is divided: a fixed share is consumed, a share goes to farming (more when food is short), a share to services (more when services lag what people at that income want), and what is left is invested in new industrial capital. Capital wears out at a fixed rate. Growth is therefore self-feeding while the three claims leave something to invest, and reverses when they do not. Part of a World3 analogue; the allocation tables are recalled from the published model, three constants fitted to pyworld3's standard run.")
            .priority(2).dt("half a year by default (dt_years)")
            .param("dt_years", param_f64(p, "dt_years", 0.5), "yr", DT_NOTE)
            .param("industrial", param_f64(p, "industrial", 2.1e11), "$", "industrial capital in the first year (World3's 1900 value)")
            .param("service", param_f64(p, "service", 1.44e11), "$", "service capital in the first year (World3's 1900 value)")
            .param("output_ratio", param_f64(p, "output_ratio", 3.0), "yr", "dollars of industrial capital per dollar of yearly output (World3)")
            .param("life_industrial", param_f64(p, "life_industrial", 14.13), "yr", "average life of industrial capital (World3 has 14; fitted)")
            .param("life_service", param_f64(p, "life_service", 20.0), "yr", "average life of service capital (World3)")
            .param("service_ratio", param_f64(p, "service_ratio", 1.0), "yr", "dollars of service capital per dollar of yearly service output (World3)")
            .param("consumption", param_f64(p, "consumption", 0.43), "", "the share of industrial output consumed (World3)")
            .param("want_a", param_f64(p, "want_a", 2.931), "", "fitted: services wanted per person are want_a·(output per person)^want_b")
            .param("want_b", param_f64(p, "want_b", 0.8928), "", "fitted")
            .param("policy_year", param_f64(p, "policy_year", 4000.0), "yr", "from this year the policy applies; 4000 means never")
            .param("policy_invest", param_f64(p, "policy_invest", 0.0), "", "added to the share of output invested from policy_year (negative: deliberately less growth)")
            .subscribe("limits.resources", "{ capital_share }").subscribe("limits.food", "{ share_of_output } the share of industrial output farming asks for").subscribe("limits.people", "{ people }")
            .publish("limits.capital", "{ output, output_per_person, services_per_person } every step")
            .publish("limits.crossing", "{ id, year, sentence } once, when industrial output per person has peaked")
            .report("limits.industrial_output", "$/yr").report("limits.industrial_output_per_person", "$/person/yr").report("limits.services_per_person", "$/person/yr").report("limits.share_invested", "1")
            .view("chart", "industrial output per person", "limits.industrial_output_per_person", "goods made per person per year, in the model's 1968 dollars: the family's measure of material standard of living")
            .view("chart", "services per person", "limits.services_per_person", "health and education among them; life expectancy and family size read this")
            .note("There is no money, debt, trade or price here: output is a physical quantity and its division follows fixed tables. A financial crisis cannot happen in this module, which matters because the writers who predict a 'great simplification' expect finance to break first.")
    }
}
impl Module for Capital {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) {
        for t in ["limits.resources", "limits.food", "limits.people"] { ctx.subscribe(t); }
        self.steps.start(ctx);
    }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "limits.resources" => { if let Some(v) = ev.data["capital_share"].as_f64() { self.share_to_resources = v; } }
            "limits.food" => { if let Some(v) = ev.data["share_of_output"].as_f64() { self.share_to_farming = v; } }
            "limits.people" => { if let Some(v) = ev.data["people"].as_f64() { self.people = v; } }
            "tick" => {
                let (t, dt) = (self.steps.years(), self.steps.dt);
                let output = self.industrial * (1.0 - self.share_to_resources) / self.output_ratio;
                let per_person = output / self.people;
                let services = self.service / self.service_ratio / self.people;
                let wanted = self.want_a * per_person.max(1e-9).powf(self.want_b);
                let to_services = interp(services / wanted, &[0.0, 0.5, 1.0, 1.5, 2.0], &[0.3, 0.2, 0.1, 0.05, 0.0]);
                let invested = (1.0 - self.share_to_farming - to_services - self.consumption).max(0.0) + if policy_on(self.policy_year, t) { self.policy_invest } else { 0.0 };
                self.industrial += (output * invested - self.industrial / self.life_industrial) * dt;
                self.service += (output * to_services - self.service / self.life_service) * dt;
                ctx.publish("limits.capital", json!({ "output": output, "output_per_person": per_person, "services_per_person": services }));
                if self.steps.whole_year() {
                    ctx.report("limits.industrial_output", "$/yr", output);
                    ctx.report("limits.industrial_output_per_person", "$/person/yr", per_person);
                    ctx.report("limits.services_per_person", "$/person/yr", services);
                    ctx.report("limits.share_invested", "1", invested);
                }
                if per_person > self.peak { self.peak = per_person; self.falling = 0; } else { self.falling += 1; }
                if !self.said_peak && self.falling as f64 * dt >= 5.0 && per_person < 0.9 * self.peak {
                    self.said_peak = true;
                    let y = (t - self.falling as f64 * dt).floor() as i64;
                    ctx.publish("limits.crossing", json!({ "id": "output-peak", "year": t.floor() as i64, "title": "Industrial output per person has peaked", "sentence": format!("{}: goods made per person have fallen a tenth below their peak of {y}. Industry is now shrinking faster than it can reinvest.", t.floor() as i64), "confidence": "model" }));
                }
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}

// -------------------------------------------------------------------------------------- agriculture

#[derive(Serialize, Deserialize)]
pub struct Agriculture {
    name: String, steps: Steps,
    land: f64, potential: f64, potential0: f64, fertility: f64, fertility0: f64,
    want_floor: f64, want_gain: f64, want_scale: f64, yield_a: f64, yield_b: f64, yield_max: f64,
    develop_share: f64, develop_cost: f64, develop_exp: f64, erosion_e: f64, land_life: f64, subsistence: f64,
    policy_year: f64, policy_yield: f64,
    inputs_smoothed: Option<f64>, food_per_person: f64,
    output: f64, output_per_person: f64, people: f64, pollution: f64,
    peak: f64, said_peak: bool, said_hunger: bool,
}
impl Agriculture {
    pub fn new(name: &str, p: &toml::Value) -> Result<Agriculture, String> {
        let potential = param_f64(p, "potential_land_ha", 2.3e9);
        let fertility = param_f64(p, "fertility", 600.0);
        Ok(Agriculture { name: name.into(), steps: Steps::new(p, 3),
            land: param_f64(p, "land_ha", 9e8), potential, potential0: potential, fertility, fertility0: fertility,
            want_floor: param_f64(p, "want_floor", 230.0), want_gain: param_f64(p, "want_gain", 3007.0), want_scale: param_f64(p, "want_scale", 2113.0),
            yield_a: param_f64(p, "yield_a", 0.2114), yield_b: param_f64(p, "yield_b", 0.696), yield_max: param_f64(p, "yield_max", 10.0),
            develop_share: param_f64(p, "develop_share", 0.802), develop_cost: param_f64(p, "develop_cost", 1000.0), develop_exp: param_f64(p, "develop_exp", 3.096),
            erosion_e: param_f64(p, "erosion_e", 3.653e-7), land_life: param_f64(p, "land_life", 6000.0), subsistence: param_f64(p, "subsistence", 230.0),
            policy_year: param_f64(p, "policy_year", 4000.0), policy_yield: param_f64(p, "policy_yield", 1.0),
            inputs_smoothed: None, food_per_person: 270.0, output: 6.65e10, output_per_person: 41.5625, people: 1.6e9, pollution: 0.18, peak: 0.0, said_peak: false, said_hunger: false })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("limits.agriculture", name, "Farmland and food. Food is land times yield. Yield is the soil's own fertility multiplied by what industrial inputs (fertiliser, machines, irrigation) buy, with diminishing returns. Farming asks industry for a share of its output, a larger share when food per person is short of what people at that income want. Part of what it gets develops new land, at a cost per hectare that climbs as the remaining land runs out; the rest raises yield. Land is lost to erosion, faster the harder it is farmed; fertility is lost to pollution and regenerates over twenty years. Part of a World3 analogue; tables recalled from the published model, eight constants fitted to pyworld3's standard run.")
            .priority(3).dt("half a year by default (dt_years)")
            .param("dt_years", param_f64(p, "dt_years", 0.5), "yr", DT_NOTE)
            .param("land_ha", param_f64(p, "land_ha", 9e8), "ha", "arable land in the first year (World3's 1900 value)")
            .param("potential_land_ha", param_f64(p, "potential_land_ha", 2.3e9), "ha", "land that could still be developed (World3's 1900 value)")
            .param("fertility", param_f64(p, "fertility", 600.0), "kg/ha/yr", "the soil's yield with no inputs, in vegetable-equivalent kilograms (World3)")
            .param("subsistence", param_f64(p, "subsistence", 230.0), "kg/person/yr", "the food a person needs (World3)")
            .param("want_floor", param_f64(p, "want_floor", 230.0), "kg/person/yr", "food wanted per person at no income")
            .param("want_gain", param_f64(p, "want_gain", 3007.0), "kg/person/yr", "fitted: food wanted is want_floor + want_gain·(1 − exp(−output per person / want_scale))")
            .param("want_scale", param_f64(p, "want_scale", 2113.0), "$/person/yr", "fitted")
            .param("yield_a", param_f64(p, "yield_a", 0.2114), "", "fitted: inputs multiply yield by 1 + yield_a·(dollars per hectare)^yield_b, up to yield_max")
            .param("yield_b", param_f64(p, "yield_b", 0.696), "", "fitted")
            .param("yield_max", param_f64(p, "yield_max", 10.0), "", "the ceiling of the yield multiplier (World3's table tops out at 10)")
            .param("develop_share", param_f64(p, "develop_share", 0.802), "", "fitted: the share of farm investment going to new land while all potential land remains; it falls in proportion as the land is used up")
            .param("develop_cost", param_f64(p, "develop_cost", 1000.0), "$/ha", "cost of developing a hectare while all potential land remains")
            .param("develop_exp", param_f64(p, "develop_exp", 3.096), "", "fitted: the cost rises as (starting potential / remaining potential)^develop_exp")
            .param("erosion_e", param_f64(p, "erosion_e", 3.653e-7), "", "fitted: the life of land is land_life·1.2·exp(−erosion_e·yield / 600), never under 4 percent of land_life (the fit put it near zero, so erosion here does not speed up with yield)")
            .param("land_life", param_f64(p, "land_life", 6000.0), "yr", "the life of farmland at 1900 yields (World3)")
            .param("policy_year", param_f64(p, "policy_year", 4000.0), "yr", "from this year the policy factor applies; 4000 means never")
            .param("policy_yield", param_f64(p, "policy_yield", 1.0), "", "the yield multiplier is multiplied by this from policy_year (better farming for the same inputs)")
            .subscribe("limits.capital", "{ output, output_per_person }").subscribe("limits.pollution", "{ index }").subscribe("limits.people", "{ people }")
            .publish("limits.food", "{ per_person, food, land_ha, yield_kg_ha, inputs_per_ha, share_of_output } every step")
            .publish("limits.crossing", "{ id, year, sentence } when food per person has peaked, and when it falls under subsistence")
            .report("limits.food_per_person", "kg/person/yr").report("limits.arable_land", "ha").report("limits.land_yield", "kg/ha/yr").report("limits.soil_fertility", "kg/ha/yr")
            .view("chart", "food per person", "limits.food_per_person", "vegetable-equivalent kilograms a year; 230 is the model's subsistence line")
            .view("chart", "farmland", "limits.arable_land", "hectares under cultivation")
            .view("chart", "yield", "limits.land_yield", "food per hectare: soil fertility times what industrial inputs buy")
            .view("crossings", "food", "limits.crossing", "")
            .note("This is the claim that the end of cheap energy ends industrial farming, in its World3 form: yield depends on inputs bought from industry, so when industry shrinks, yield falls back toward what the soil gives alone. There is no climate here, no water, no diet change and no trade; the planet tier of this simulator computes warming separately and nothing joins them yet.")
    }
}
impl Module for Agriculture {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) {
        for t in ["limits.capital", "limits.pollution", "limits.people"] { ctx.subscribe(t); }
        self.steps.start(ctx);
    }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "limits.capital" => {
                if let Some(v) = ev.data["output"].as_f64() { self.output = v; }
                if let Some(v) = ev.data["output_per_person"].as_f64() { self.output_per_person = v; }
            }
            "limits.pollution" => { if let Some(v) = ev.data["index"].as_f64() { self.pollution = v; } }
            "limits.people" => { if let Some(v) = ev.data["people"].as_f64() { self.people = v; } }
            "tick" => {
                let (t, dt) = (self.steps.years(), self.steps.dt);
                let wanted = self.want_floor + self.want_gain * (1.0 - (-self.output_per_person / self.want_scale).exp());
                let share = interp(self.food_per_person / wanted, &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5], &[0.4, 0.2, 0.1, 0.025, 0.0, 0.0]);
                let inputs = self.output * share;
                let smoothed = match self.inputs_smoothed { None => inputs, Some(s) => s + (inputs - s) * dt / 2.0 };
                self.inputs_smoothed = Some(smoothed);
                let to_land = self.develop_share * self.potential.max(0.0) / self.potential0;
                let cost = self.develop_cost * (self.potential0 / self.potential.max(1e7)).powf(self.develop_exp);
                let developed = (smoothed * to_land / cost).min(self.potential.max(0.0) / dt);
                let per_ha = smoothed * (1.0 - to_land) / self.land;
                let policy = if policy_on(self.policy_year, t) { self.policy_yield } else { 1.0 };
                let multiplier = (1.0 + self.yield_a * per_ha.powf(self.yield_b)).min(self.yield_max) * policy;
                let degrade = interp(self.pollution, &[0.0, 10.0, 20.0, 30.0], &[0.0, 0.1, 0.3, 0.5]);
                self.fertility += ((self.fertility0 - self.fertility) / 20.0 - self.fertility * degrade) * dt;
                let land_yield = self.fertility * multiplier;
                let food = land_yield * self.land * 0.7 * 0.9;
                self.food_per_person = food / self.people;
                let life = self.land_life * (1.2 * (-self.erosion_e * land_yield / 600.0).exp()).max(0.04);
                let eroded = self.land / life;
                self.land += (developed - eroded) * dt;
                self.potential -= developed * dt;
                ctx.publish("limits.food", json!({ "per_person": self.food_per_person, "food": food, "land_ha": self.land, "yield_kg_ha": land_yield, "inputs_per_ha": per_ha, "share_of_output": share }));
                if self.steps.whole_year() {
                    ctx.report("limits.food_per_person", "kg/person/yr", self.food_per_person);
                    ctx.report("limits.arable_land", "ha", self.land);
                    ctx.report("limits.land_yield", "kg/ha/yr", land_yield);
                    ctx.report("limits.soil_fertility", "kg/ha/yr", self.fertility);
                }
                let y = t.floor() as i64;
                if self.food_per_person > self.peak { self.peak = self.food_per_person; }
                if !self.said_peak && self.food_per_person < 0.9 * self.peak {
                    self.said_peak = true;
                    ctx.publish("limits.crossing", json!({ "id": "food-peak", "year": y, "title": "Food per person is falling", "sentence": format!("{y}: food per person is a tenth below its peak. Farms are getting less from industry, and yields are falling back toward what the soil gives alone."), "confidence": "model" }));
                }
                if !self.said_hunger && self.said_peak && self.food_per_person < self.subsistence {
                    self.said_hunger = true;
                    ctx.publish("limits.crossing", json!({ "id": "food-subsistence", "year": y, "title": "Food per person is below subsistence", "sentence": format!("{y}: there is less food per person than a person needs. From here the death rate is set by hunger."), "confidence": "model" }));
                }
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}

// ---------------------------------------------------------------------------------------- pollution

#[derive(Serialize, Deserialize)]
pub struct Pollution {
    name: String, steps: Steps,
    stock: f64, unit_1970: f64, delay: f64, from_industry: f64, from_farming: f64, policy_year: f64, policy_pollution: f64,
    stages: Option<[f64; 3]>, index: f64,
    people: f64, use_per_person: f64, inputs_per_ha: f64, land: f64,
    peak: f64, said_peak: bool,
}
impl Pollution {
    pub fn new(name: &str, p: &toml::Value) -> Result<Pollution, String> {
        let (stock, unit) = (param_f64(p, "initial", 2.5e7), param_f64(p, "unit_1970", 1.36e8));
        Ok(Pollution { name: name.into(), steps: Steps::new(p, 4), stock, unit_1970: unit, delay: param_f64(p, "delay_years", 20.0),
            from_industry: param_f64(p, "from_industry", 0.02156), from_farming: param_f64(p, "from_farming", 0.0008938),
            policy_year: param_f64(p, "policy_year", 4000.0), policy_pollution: param_f64(p, "policy_pollution", 1.0),
            stages: None, index: stock / unit, people: 1.6e9, use_per_person: 0.0, inputs_per_ha: 5.0, land: 9e8, peak: 0.0, said_peak: false })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("limits.pollution", name, "Persistent pollution as one stock, measured against its 1970 level. It is made in proportion to resource use and to the industrial inputs put on farmland, appears twenty years after it is made, and is absorbed at a rate that slows as the stock grows: the half-life is a year and a half at the 1970 level and lengthens with every multiple of it. High pollution shortens lives and degrades soil. Part of a World3 analogue; the half-life table is recalled from the published model, two constants fitted to pyworld3's standard run.")
            .priority(4).dt("half a year by default (dt_years)")
            .param("dt_years", param_f64(p, "dt_years", 0.5), "yr", DT_NOTE)
            .param("initial", param_f64(p, "initial", 2.5e7), "pollution units", "the stock in the first year (World3's 1900 value)")
            .param("unit_1970", param_f64(p, "unit_1970", 1.36e8), "pollution units", "the stock World3 had in 1970, which is the index's 1")
            .param("delay_years", param_f64(p, "delay_years", 20.0), "yr", "between making pollution and its appearing, as three stages in a row (World3)")
            .param("from_industry", param_f64(p, "from_industry", 0.02156), "", "fitted: the share of resource use that becomes persistent pollution (World3 has 0.02), then times 0.1 toxicity and a persistence of 10")
            .param("from_farming", param_f64(p, "from_farming", 0.0008938), "", "fitted: the share of farm inputs that becomes persistent pollution (World3 has 0.001)")
            .param("policy_year", param_f64(p, "policy_year", 4000.0), "yr", "from this year the policy factor applies; 4000 means never")
            .param("policy_pollution", param_f64(p, "policy_pollution", 1.0), "", "pollution made per unit of activity is multiplied by this from policy_year")
            .subscribe("limits.resources", "{ use_per_person }").subscribe("limits.food", "{ inputs_per_ha, land_ha }").subscribe("limits.people", "{ people }")
            .publish("limits.pollution", "{ index } every step").publish("limits.crossing", "{ id, year, sentence } once, when the pollution index has peaked")
            .report("limits.pollution_index", "1")
            .view("chart", "persistent pollution", "limits.pollution_index", "1 is the level of 1970")
            .note("One stock stands for every long-lived pollutant. It is not carbon dioxide and this module does not warm anything: the planet tier of this simulator computes the carbon cycle and the warming from recorded emissions, separately. Joining the two (industrial output setting emissions, warming cutting yields) is the obvious next link and is not made.")
    }
}
impl Module for Pollution {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) {
        for t in ["limits.resources", "limits.food", "limits.people"] { ctx.subscribe(t); }
        self.steps.start(ctx);
    }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "limits.resources" => { if let Some(v) = ev.data["use_per_person"].as_f64() { self.use_per_person = v; } }
            "limits.food" => {
                if let Some(v) = ev.data["inputs_per_ha"].as_f64() { self.inputs_per_ha = v; }
                if let Some(v) = ev.data["land_ha"].as_f64() { self.land = v; }
            }
            "limits.people" => { if let Some(v) = ev.data["people"].as_f64() { self.people = v; } }
            "tick" => {
                let (t, dt) = (self.steps.years(), self.steps.dt);
                let policy = if policy_on(self.policy_year, t) { self.policy_pollution } else { 1.0 };
                let made = (self.people * self.use_per_person * self.from_industry * 0.1 * 10.0 + self.inputs_per_ha * self.land * self.from_farming) * policy;
                let mut s = self.stages.unwrap_or([made; 3]);
                let stage = self.delay / 3.0;
                s[0] += (made - s[0]) * dt / stage; s[1] += (s[0] - s[1]) * dt / stage; s[2] += (s[1] - s[2]) * dt / stage;
                self.stages = Some(s);
                let half_life = 1.5 * (1.0 + 0.04 * (self.index - 1.0));
                self.stock = (self.stock + (s[2] - self.stock / (1.4 * half_life)) * dt).max(0.0);
                self.index = self.stock / self.unit_1970;
                ctx.publish("limits.pollution", json!({ "index": self.index }));
                if self.steps.whole_year() { ctx.report("limits.pollution_index", "1", self.index); }
                if self.index > self.peak { self.peak = self.index; }
                if !self.said_peak && self.peak > 2.0 && self.index < 0.9 * self.peak {
                    self.said_peak = true;
                    let y = t.floor() as i64;
                    ctx.publish("limits.crossing", json!({ "id": "pollution-peak", "year": y, "title": "Pollution has peaked", "sentence": format!("{y}: persistent pollution is falling from a peak of {:.0} times its 1970 level, because the industry that made it has shrunk.", self.peak), "confidence": "model" }));
                }
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}

// ------------------------------------------------------------------------------------------- people

#[derive(Serialize, Deserialize)]
pub struct People {
    name: String, steps: Steps,
    people: f64, life_base: f64, life_factor: f64, death_a: f64, death_b: f64, birth_k: f64, subsistence: f64, health_change: f64,
    policy_year: f64, policy_births: f64,
    health: Option<f64>, life_seen: f64, income_slow: Option<f64>, income_fast: Option<f64>, control: Option<f64>,
    food_per_person: f64, services: f64, output_per_person: f64, pollution: f64,
    peak: f64, said_peak: bool, life_peak: f64, said_life: bool,
}
impl People {
    pub fn new(name: &str, p: &toml::Value) -> Result<People, String> {
        let life_base = param_f64(p, "life_base", 28.0);
        Ok(People { name: name.into(), steps: Steps::new(p, 5),
            people: param_f64(p, "people", 1.6e9), life_base, life_factor: param_f64(p, "life_factor", 0.9827),
            death_a: param_f64(p, "death_a", 1.321), death_b: param_f64(p, "death_b", 0.008356), birth_k: param_f64(p, "birth_k", 0.007209),
            subsistence: param_f64(p, "subsistence", 230.0), health_change: param_f64(p, "health_change", 1940.0),
            policy_year: param_f64(p, "policy_year", 4000.0), policy_births: param_f64(p, "policy_births", 1.0),
            health: None, life_seen: life_base, income_slow: None, income_fast: None, control: None,
            food_per_person: 270.0, services: 90.0, output_per_person: 41.5625, pollution: 0.18, peak: 0.0, said_peak: false, life_peak: 0.0, said_life: false })
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        Describe::new("limits.people", name, "The world's people as one stock. Life expectancy is a base of 28 years multiplied by what food, health services and pollution each do to it; the death rate follows from it. Births follow from the family size people want, which falls as income rises and as fewer children die, limited by how many children are biologically possible and by how well births can be controlled, which services pay for. Part of a World3 analogue: World3 keeps four age groups and this keeps one, so the momentum that an age structure gives a population is only approximated; the tables are recalled from the published model, four constants fitted to pyworld3's standard run.")
            .priority(5).dt("half a year by default (dt_years)")
            .param("dt_years", param_f64(p, "dt_years", 0.5), "yr", DT_NOTE)
            .param("people", param_f64(p, "people", 1.6e9), "people", "in the first year (World3's 1900 value)")
            .param("life_base", param_f64(p, "life_base", 28.0), "yr", "life expectancy with subsistence food, no health services and no pollution (World3)")
            .param("life_factor", param_f64(p, "life_factor", 0.9827), "", "fitted: stands in for World3's crowding multiplier")
            .param("death_a", param_f64(p, "death_a", 1.321), "", "fitted: deaths per person per year are (death_a − death_b·life expectancy) / life expectancy, the bracket standing in for the age structure")
            .param("death_b", param_f64(p, "death_b", 0.008356), "1/yr", "fitted")
            .param("birth_k", param_f64(p, "birth_k", 0.007209), "1/yr", "fitted: births per person per year are this times the total fertility; it stands for the share of people of childbearing age over the thirty years they are")
            .param("subsistence", param_f64(p, "subsistence", 230.0), "kg/person/yr", "the food a person needs (World3)")
            .param("health_change", param_f64(p, "health_change", 1940.0), "yr", "the year from which health services lengthen life more per dollar (World3's two tables)")
            .param("policy_year", param_f64(p, "policy_year", 4000.0), "yr", "from this year the policy factor applies; 4000 means never")
            .param("policy_births", param_f64(p, "policy_births", 1.0), "", "the family size people want is multiplied by this from policy_year")
            .subscribe("limits.food", "{ per_person }").subscribe("limits.capital", "{ output_per_person, services_per_person }").subscribe("limits.pollution", "{ index }")
            .publish("limits.people", "{ people, life_expectancy, births, deaths } every step, and once at the start")
            .publish("limits.crossing", "{ id, year, sentence } when the population has peaked, and when life expectancy has fallen five years from its peak")
            .ledger("people", "individuals", 1.0)
            .report("limits.people", "people").report("limits.life_expectancy", "yr").report("limits.birth_rate", "per 1000/yr").report("limits.death_rate", "per 1000/yr")
            .view("chart", "people", "limits.people", "the world's population")
            .view("chart", "life expectancy", "limits.life_expectancy", "years, from food, health services and pollution")
            .view("chart", "births and deaths", "limits.birth_rate,limits.death_rate", "per thousand people a year; the population falls where the death rate is above the birth rate")
            .view("crossings", "what happens, in order", "limits.crossing", "every threshold the five modules report, as sentences")
            .note("Deaths here are a rate applied to everyone alike. Nothing distinguishes a region, a class or a cause, and no government exists to fail: the decline in this family of models is a smooth worsening of averages, which is its best-known weakness as a picture of how societies break.")
    }
}
impl Module for People {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) {
        for t in ["limits.food", "limits.capital", "limits.pollution"] { ctx.subscribe(t); }
        ctx.ledger("people", "individuals", 1.0);
        ctx.declare_stock("people", "living", self.people);
        ctx.publish("limits.people", json!({ "people": self.people }));
        self.steps.start(ctx);
    }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        match ev.topic.as_str() {
            "limits.food" => { if let Some(v) = ev.data["per_person"].as_f64() { self.food_per_person = v; } }
            "limits.capital" => {
                if let Some(v) = ev.data["output_per_person"].as_f64() { self.output_per_person = v; }
                if let Some(v) = ev.data["services_per_person"].as_f64() { self.services = v; }
            }
            "limits.pollution" => { if let Some(v) = ev.data["index"].as_f64() { self.pollution = v; } }
            "tick" => {
                let (t, dt) = (self.steps.years(), self.steps.dt);
                const TENS: [f64; 9] = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0];
                let from_food = interp(self.food_per_person / self.subsistence, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0], &[0.0, 1.0, 1.2, 1.3, 1.35, 1.4]);
                let bought = interp(self.services, &[0.0, 250.0, 500.0, 750.0, 1000.0, 1250.0, 1500.0, 1750.0, 2000.0], &[0.0, 20.0, 50.0, 95.0, 140.0, 175.0, 200.0, 220.0, 230.0]);
                let health = match self.health { None => bought, Some(h) => h + (bought - h) * dt / 20.0 };
                self.health = Some(health);
                let hx = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0];
                let from_health = if t >= self.health_change { interp(health, &hx, &[1.0, 1.4, 1.6, 1.8, 1.95, 2.0]) } else { interp(health, &hx, &[1.0, 1.1, 1.4, 1.6, 1.7, 1.8]) };
                let from_pollution = interp(self.pollution, &[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0], &[1.0, 0.99, 0.97, 0.95, 0.90, 0.85, 0.75, 0.65, 0.55, 0.40, 0.20]);
                let life = (self.life_base * from_food * from_health * from_pollution * self.life_factor).max(1.0);
                let death_rate = (1.0 / life) * (self.death_a - self.death_b * life).max(0.5);
                self.life_seen += (life - self.life_seen) * dt / 20.0;
                let income = self.output_per_person;
                let slow = match self.income_slow { None => income, Some(v) => v + (income - v) * dt / 20.0 };
                let fast = match self.income_fast { None => income, Some(v) => v + (income - v) * dt / 3.0 };
                self.income_slow = Some(slow); self.income_fast = Some(fast);
                let possible = 12.0 * interp(life, &TENS, &[0.0, 0.2, 0.4, 0.6, 0.8, 0.9, 1.0, 1.05, 1.1]);
                let compensate = interp(self.life_seen, &TENS, &[3.0, 2.1, 1.6, 1.4, 1.3, 1.2, 1.1, 1.05, 1.0]);
                let norm = interp(slow, &[0.0, 200.0, 400.0, 600.0, 800.0], &[1.25, 1.0, 0.9, 0.8, 0.75]);
                let expectation = interp((income - fast) / fast.max(1e-9), &[-0.2, -0.1, 0.0, 0.1, 0.2], &[0.5, 0.6, 0.7, 0.85, 1.0]);
                let policy = if policy_on(self.policy_year, t) { self.policy_births } else { 1.0 };
                let wanted = 4.0 * norm * expectation * compensate * policy;
                let need = possible / wanted.max(1e-9) - 1.0;
                let spent = interp(need, &[0.0, 2.0, 4.0, 6.0, 8.0, 10.0], &[0.0, 0.005, 0.015, 0.025, 0.03, 0.035]) * self.services;
                let control = match self.control { None => spent, Some(c) => c + (spent - c) * dt / 20.0 };
                self.control = Some(control);
                let effective = interp(control, &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0], &[0.75, 0.85, 0.9, 0.95, 0.98, 0.99, 1.0]);
                let fertility = possible.min(possible * (1.0 - effective) + wanted * effective);
                let (births, deaths) = (fertility * self.people * self.birth_k, self.people * death_rate);
                if self.steps.whole_year() {
                    ctx.report("limits.people", "people", self.people);
                    ctx.report("limits.life_expectancy", "yr", life);
                    ctx.report("limits.birth_rate", "per 1000/yr", 1000.0 * births / self.people);
                    ctx.report("limits.death_rate", "per 1000/yr", 1000.0 * death_rate);
                }
                let y = t.floor() as i64;
                if self.people > self.peak { self.peak = self.people; }
                if !self.said_peak && self.people < 0.98 * self.peak {
                    self.said_peak = true;
                    ctx.publish("limits.crossing", json!({ "id": "people-peak", "year": y, "title": "The population is falling", "sentence": format!("{y}: the world's population has fallen from its peak of {:.1} billion, because more people are dying each year than are born.", self.peak / 1e9), "confidence": "model" }));
                }
                if life > self.life_peak { self.life_peak = life; }
                if !self.said_life && life < self.life_peak - 5.0 {
                    self.said_life = true;
                    ctx.publish("limits.crossing", json!({ "id": "life-falls", "year": y, "title": "Lives are getting shorter", "sentence": format!("{y}: life expectancy is {:.0} years, five years below its peak of {:.0}, as food and health services per person fall.", life, self.life_peak), "confidence": "model" }));
                }
                ctx.transfer("people", "unborn", "living", births * dt);
                ctx.transfer("people", "living", "dead", deaths * dt);
                self.people += (births - deaths) * dt;
                ctx.declare_stock("people", "living", self.people);
                ctx.publish("limits.people", json!({ "people": self.people, "life_expectancy": life, "births": births, "deaths": deaths }));
                self.steps.next(ctx);
            }
            _ => {}
        }
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { *self = serde_json::from_value(v).unwrap(); }
}

// -------------------------------------------------------------------------------------- the record

/// `obs.table`: a table of yearly values from a record folder, reported as series on the first of
/// January so a run can be scored against them. Knows nothing of what the columns mean.
#[derive(Serialize, Deserialize)]
pub struct Table {
    name: String, folder: String, file: String, prefix: String, columns: Vec<(String, String)>,
    #[serde(skip)] rows: BTreeMap<i64, Vec<Option<f64>>>,
}
fn columns_of(p: &toml::Value) -> Vec<(String, String)> {
    p.get("columns").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|c| {
        let a = c.as_array()?;
        Some((a.first()?.as_str()?.to_string(), a.get(1).and_then(|u| u.as_str()).unwrap_or("").to_string()))
    }).collect()
}
impl Table {
    pub fn new(name: &str, p: &toml::Value) -> Result<Table, String> {
        let mut t = Table { name: name.into(), folder: param_str(p, "folder", "").to_string(), file: param_str(p, "file", "").to_string(),
            prefix: param_str(p, "prefix", "obs.").to_string(), columns: columns_of(p), rows: BTreeMap::new() };
        if t.folder.is_empty() || t.file.is_empty() { return Err(format!("{name}: obs.table needs folder and file")); }
        if t.columns.is_empty() { return Err(format!("{name}: obs.table needs columns = [[\"name\", \"unit\"], ...]")); }
        t.load()?;
        Ok(t)
    }
    fn load(&mut self) -> Result<(), String> {
        let path = esim_registry::paths::event(&self.folder).join(&self.file);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut lines = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
        let head: Vec<&str> = lines.next().ok_or("empty table")?.split(',').map(|s| s.trim()).collect();
        let idx: Vec<usize> = self.columns.iter().map(|(c, _)| head.iter().position(|h| h == c).ok_or(format!("{}: no column {c}", path.display()))).collect::<Result<_, _>>()?;
        for line in lines {
            let cells: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            let Some(y) = cells.first().and_then(|s| s.parse::<i64>().ok()) else { continue };
            self.rows.insert(y, idx.iter().map(|i| cells.get(*i).and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite())).collect());
        }
        Ok(())
    }
    pub fn describe(name: &str, p: &toml::Value) -> Describe {
        let prefix = param_str(p, "prefix", "obs.").to_string();
        let mut d = Describe::new("obs.table", name, "A table of yearly values read from a record folder and reported as series on the first of each January, so that a run can be drawn beside them and scored against them. The module knows nothing of what the columns mean: the folder's README says where each came from.")
            .priority(6).dt("1 year (1 January)")
            .param("folder", param_str(p, "folder", ""), "", "the record folder, under the project's or the engine's data/events")
            .param("file", param_str(p, "file", ""), "", "a CSV whose first column is the year")
            .param("prefix", prefix.clone(), "", "put before each column's name to make the series name")
            .param("columns", format!("{:?}", columns_of(p).iter().map(|c| c.0.clone()).collect::<Vec<_>>()), "", "the columns to report, each with its unit");
        for (c, unit) in columns_of(p) { d = d.report(&format!("{prefix}{c}"), &unit); }
        d
    }
}
impl Module for Table {
    fn name(&self) -> &str { &self.name }
    fn init(&mut self, ctx: &mut Ctx) { ctx.schedule_with_priority(esim_kernel::Duration::secs(0), 6, "tick", json!(null)); }
    fn handle(&mut self, ev: &Event, ctx: &mut Ctx) {
        if ev.topic != "tick" { return; }
        let y = year_of(ctx.now());
        if ctx.now() == year_start(y) {
            if let Some(row) = self.rows.get(&y) {
                for ((c, unit), v) in self.columns.iter().zip(row) { if let Some(v) = v { ctx.report(&format!("{}{}", self.prefix, c), unit, *v); } }
            }
        }
        ctx.schedule_with_priority(year_start(y + 1).since(ctx.now()), 6, "tick", json!(null));
    }
    fn snapshot(&self) -> serde_json::Value { serde_json::to_value(self).unwrap() }
    fn restore(&mut self, v: serde_json::Value) { let mut t: Table = serde_json::from_value(v).unwrap(); t.load().expect("table reload"); *self = t; }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_years_land_on_the_first_of_january() {
        assert_eq!(instant(1900.0).to_iso(), "1900-01-01T00:00:00Z");
        assert_eq!(instant(2000.0).to_iso(), "2000-01-01T00:00:00Z");
        assert!(instant(1900.5).to_iso().starts_with("1900-07-0"));
    }
    #[test]
    fn interpolation_clamps_and_joins() {
        assert_eq!(interp(-1.0, &[0.0, 1.0], &[2.0, 4.0]), 2.0);
        assert_eq!(interp(0.5, &[0.0, 1.0], &[2.0, 4.0]), 3.0);
        assert_eq!(interp(9.0, &[0.0, 1.0], &[2.0, 4.0]), 4.0);
    }
}
