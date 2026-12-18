# bioregions: the record folder of the regional model

Read by `regions.states`, `regions.farms`, `regions.trade` and `regions.people` (`crates/modules/src/regions.rs`).
Written on 2026-12-18 by `web/scripts/bioregions-build.py` in the hub repository, which says how each file is made.

| file | what |
| --- | --- |
| `oneearth-bioregions.json` | the 185 bioregions with the RESOLVE ecoregions in each, by `ECO_ID` |
| `bioregions.csv` | one row per bioregion that has land on a tenth-of-a-degree grid (184) |
| `pieces.csv` | one row per piece: the part of a bioregion inside a state, with the people there in 2020, its area and the hectares its biome allows to be farmed |
| `states.csv` | one row per state: people, cropland, grazing land and income per person in 1900 |
| `record.csv` | each state every fifth year from 1900: people, life expectancy, cropland, income. What the model is fitted to and scored against |
| `tools/` | the Python prototype of the model and the fit, kept as instruments. The engine does not run them |

## Sources and licences

- **Bioregions**: One Earth Bioregions Framework, One Earth. {2023} Los Angeles, CA. oneearth.org. Licensed
  CC BY-NC 4.0: non-commercial use only, with that citation. The membership was read on 2026-12-18 from the public
  pages of oneearth.org (one JSON answer per bioregion), not from the shapefile, which is behind a request form.
  The licence statement on the site names the shapefile; treating the page data as under the same licence is this
  project's reading. Anything derived from this file (`bioregions.csv`, `pieces.csv`, the map in the hub) carries the
  same non-commercial condition.
- **Ecoregions**: RESOLVE Ecoregions 2017 (Dinerstein et al. 2017, BioScience 67(6):534), CC BY 4.0.
- **People in 2020**: WorldPop 2020, 1 km, CC BY 4.0.
- **State outlines**: Natural Earth 1:50m, public domain.
- **States' histories**: Our World in Data grapher tables fetched 2026-12-18: population (HYDE, Gapminder, UN),
  life expectancy (UN, HMD, Riley), GDP per person (Maddison Project Database), cropland and grazing land (HYDE 3.3).
  Our World in Data publishes under CC BY 4.0; the underlying sources' own terms were not read that day.

## Known faults in the tables

- One Earth's site lists three bioregions' ecoregions wrongly or twice; the corrections are noted inside the JSON
  (`notes`, `shared_with`). An ecoregion listed under several bioregions is divided cell by cell to the nearest.
  Ecoregions 54 and 400 are listed under none and go to the nearest bioregion of their realm.
- Income in 1900 is stated for 47 states, carried back from a later year at the world's pace for 95, borrowed from
  neighbours for 54 and a flat 700 dollars for 10 (`income_1900_from`).
- The farmable share of each biome is a judgement (the `SUIT` table in the build script), scaled to nothing: it
  gives 3.05 billion hectares against World3's 3.2.
- About 10 million people live in slivers and territories with no state history and are left out.
- A state's borders are today's for the whole run.

## How the fit was made

`tools/grid.py` fits eleven constants by least squares to `record.csv`, 1905 to 2020 (log of each state's people,
its life expectancy, the world's cropland), once for each of three resource stocks. The costs were 15.3 (World3's
stock), 12.7 (twice) and 12.6 (ten times). Fitting only to 2000 or 2010 and testing on the years after roughly
doubled the error on people, so the constants in use are fitted to the whole record and no hold-out remains.
Each fit is a local optimum of a model with more freedom than the record constrains.
