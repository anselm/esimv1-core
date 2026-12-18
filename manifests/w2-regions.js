// The world in states and bioregions, 1900 to 2300. People live and farm in pieces, each the part of one
// bioregion inside one state. States hold industry and trade food across their borders; bioregions hold the
// land. Resources and the persistent pollution are the world's, in the limits family's own modules.
// The constants marked "fitted" in crates/modules/src/regions.rs were fitted to each state's recorded people
// and life expectancy and the world's cropland, 1905 to 2020 (data/events/bioregions/record.csv). The record
// does not settle the resource assumption: ten times World3's stock fits it best and World3's own fits it
// a fifth worse, each with its own other constants. This manifest carries the best fit. Everything after 2023 is the model running on, not a forecast.

const dt_years = 0.5;
const folder = "bioregions";

const run = {
  name: "w2-regions",
  start: "1900-01-01", end: "2300-01-01", seed: 1, close_every: "365d",
  notes: "206 states, 185 bioregions, the pieces where they overlap; half-year steps. Fitted to the record to 2020 and run on to 2300.",
};

const resources = { kind: "limits.resources", params: { dt_years, initial: 1e13 } };
// the living systems of each bioregion, and the collected cases of what people did to them: every case's start,
// duration and size is a guess (data/events/human-impacts.toml); soil and water reach the harvest
const nature = { kind: "regions.nature", params: { dt_years, folder } };
const states = { kind: "regions.states", params: { dt_years, folder } };
const farms = { kind: "regions.farms", params: { dt_years, folder } };
const trade = { kind: "regions.trade", params: { folder } };
// the record to 2020 shows none of the harm the limits family's pollution does to soil and lives, so the fit set
// both sources near nothing; the "pollution as World3 has it" variant restores them
const pollution = { kind: "limits.pollution", params: { dt_years, from_industry: 0.0002, from_farming: 0.000005 } };
const people = { kind: "regions.people", params: { dt_years, folder } };

const record = {
  kind: "obs.table",
  params: { folder: "limits", file: "world-record.csv", prefix: "record.", columns: [["people", "people"], ["life_expectancy", "yr"]] },
};

const audit = { scores: [["regions.people", "record.people"], ["regions.life_expectancy", "record.life_expectancy"]] };

export { run, resources, nature, states, farms, trade, pollution, people, record, audit };
