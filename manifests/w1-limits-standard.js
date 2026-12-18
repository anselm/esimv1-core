// A World3 analogue, 1900 to 2300 (World3 itself stops at 2100; the two centuries after are this analogue running on): the world as one place, in five modules that meet only on the bus.
// Resources, capital, agriculture, pollution and people each publish their state twice a year and read
// the others'. The defaults follow the standard run of World3 (constants fitted to pyworld3's output;
// see crates/modules/src/limits.rs). Two records run beside it: that standard run, which the analogue
// was fitted to, and what happened to the world's population and life expectancy, which it was not.

const dt_years = 0.5;

const run = {
  name: "w1-limits-standard",
  start: "1900-01-01", end: "2300-01-01", seed: 1, close_every: "365d",
  notes: "One world, five stocks, half-year steps. An analogue of World3's standard run, not a forecast.",
};

const resources = { kind: "limits.resources", params: { dt_years } };
const capital = { kind: "limits.capital", params: { dt_years } };
const agriculture = { kind: "limits.agriculture", params: { dt_years } };
const pollution = { kind: "limits.pollution", params: { dt_years } };
const people = { kind: "limits.people", params: { dt_years } };

const world3 = {
  kind: "obs.table",
  params: {
    folder: "limits", file: "world3-standard.csv", prefix: "world3.",
    columns: [["people", "people"], ["industrial_output_per_person", "$/person/yr"], ["food_per_person", "kg/person/yr"],
      ["resources_left", "1"], ["pollution_index", "1"], ["life_expectancy", "yr"], ["arable_land", "ha"], ["services_per_person", "$/person/yr"]],
  },
};
const record = {
  kind: "obs.table",
  params: { folder: "limits", file: "world-record.csv", prefix: "record.", columns: [["people", "people"], ["life_expectancy", "yr"]] },
};

const audit = {
  scores: [
    ["limits.people", "world3.people"], ["limits.industrial_output_per_person", "world3.industrial_output_per_person"],
    ["limits.food_per_person", "world3.food_per_person"], ["limits.resources_left", "world3.resources_left"],
    ["limits.pollution_index", "world3.pollution_index"], ["limits.life_expectancy", "world3.life_expectancy"],
    ["limits.people", "record.people"], ["limits.life_expectancy", "record.life_expectancy"],
  ],
};

export { run, resources, capital, agriculture, pollution, people, world3, record, audit };
