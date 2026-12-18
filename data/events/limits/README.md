# Records for the limits family (the World3 analogue)

Written 2026-12-17 by Claude (Fable 5.2). Two tables, both read by `obs.table`.

## world3-standard.csv

The standard run of World3 as computed by pyworld3 1.1 (C. Vanwynsberghe, github.com/cvanwynsberghe/pyworld3,
licence CeCILL 2.1), 1900 to 2100 with a half-year step, written out at whole years on 2026-12-17. pyworld3 was run
as an instrument; none of its code or tables is in this repository. The columns are its `pop`, `iopc`, `fpc`,
`nrfr`, `ppolx`, `le`, `al`, `sopc`, `cbr` and `cdr`, renamed. This is the output of a model, not an observation:
the analogue's constants were fitted to it, so a good score against it says only that the analogue reproduces it.

## world-record.csv

What happened. World population and period life expectancy at birth, 1900 to 2023, from Our World in Data's
grapher files `population` and `life-expectancy` for the entity World, fetched 2026-12-17. Their stated sources:
population from HYDE (2023), Gapminder (2022) and UN WPP (2024); life expectancy from Riley (2005), Zijdeman et al.
(2015), HMD (2025) and UN WPP (2024), "with major processing by Our World in Data". Life expectancy before 1950 is
given only for a few years. The files' metadata names no licence; Our World in Data's general terms are recalled as
CC BY 4.0 and were not read in this session. Nothing was fitted to this table.
