#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
# SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
"""Writes core/src/phrase/lunar_years.rs: the lunar calendar's months of 1900 to 2100, worked out by GB/T 33661-2017
(the day of the new moon at UTC+8 starts a month, the solstice's month is the 11th, the first month without a major
solar term in a year of 13 is the leap one) from JPL's DE440 ephemeris (public domain) with Skyfield (MIT), but for
ISSUED. Needs `pip install skyfield` and de440s.bsp of https://ssd.jpl.nasa.gov/ftp/eph/planets/bsp/ :

    python3 tools/lunar_years.py de440s.bsp > core/src/phrase/lunar_years.rs
    python3 tools/lunar_years.py de440s.bsp --check <dir>

--check compares every day with the Hong Kong Observatory's tables, T1901c.txt to T2100c.txt of
https://www.hko.gov.hk/tc/gts/time/calendar/text/files/ , and prints where they part.
"""
import re
import sys
from bisect import bisect_right
from datetime import date, datetime, timedelta
from pathlib import Path

import numpy as np
from skyfield.api import load, load_file
from skyfield.framelib import ecliptic_frame
from skyfield.searchlib import find_discrete

FIRST, LAST = 1900, 2100

# The calendar was reckoned at Beijing's own mean time (UT+7:46) till 1929: these months, whose new moon came within
# 14 minutes after UTC+8's midnight, began a day earlier in the calendar issued then.
ISSUED = {
    date(1914, 11, 18): date(1914, 11, 17),
    date(1916, 2, 4): date(1916, 2, 3),
    date(1920, 11, 11): date(1920, 11, 10),
}

# no leap second since 2017, and none assumed
TT_UTC = 69.184 / 86400


def sky(path):
    """The days at UTC+8 of the new moons, and of the major solar terms with each's twelfth of the year."""
    ts, eph = load.timescale(builtin=True), load_file(path)
    earth = eph["earth"]

    def longitude(t, body):
        return earth.at(t).observe(eph[body]).apparent().frame_latlon(ecliptic_frame)[1].degrees

    def waning(t):
        return ((longitude(t, "moon") - longitude(t, "sun")) % 360 // 180).astype(int)

    def twelfth(t):
        return (longitude(t, "sun") // 30).astype(int)

    waning.step_days, twelfth.step_days = 5, 7

    def day(t):
        year = t.tt_calendar()[0]
        if year < 1972:
            behind = t.tt - t.ut1
        elif year < 2017:
            return (t.utc_datetime().replace(tzinfo=None) + timedelta(hours=8)).date()
        else:
            behind = TT_UTC
        return (datetime(2000, 1, 1, 12) + timedelta(days=t.tt - behind - 2451545.0, hours=8)).date()

    span = ts.tt(FIRST - 2, 11, 1), ts.tt(LAST + 2, 3, 1)
    moons = [day(t) for t, v in zip(*find_discrete(*span, waning)) if v == 0]
    terms = [(day(t), int(v)) for t, v in zip(*find_discrete(*span, twelfth))]
    return moons, terms


def years(moons, terms):
    """By year, its months: (first day, number, leap, days)."""
    solstices = [bisect_right(moons, d) - 1 for d, twelfth in terms if twelfth == 9]
    days = sorted(d for d, _ in terms)
    out, year = {}, None
    for start, end in zip(solstices, solstices[1:]):
        leap = None
        if end - start == 13:
            leap = next(i for i in range(start + 1, end) if bisect_right(days, moons[i + 1] - timedelta(1)) == bisect_right(days, moons[i] - timedelta(1)))
        number = 11
        for i in range(start, end):
            if i not in (start, leap):
                number = number % 12 + 1
            if number == 1 and i != leap:
                year = moons[i].year
            out.setdefault(year, []).append((moons[i], number, i == leap, (moons[i + 1] - moons[i]).days))
    return {y: out[y] for y in range(FIRST, LAST + 1)}


def packed(months):
    bits = sum(1 << i for i, m in enumerate(months) if m[3] == 30)
    return bits | next((number for _, number, leap, _ in months if leap), 0) << 13


def written(table):
    out = ["// SPDX-License-Identifier: LGPL-2.1-or-later"]
    out += ["// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors", ""]
    out += ["// Written by tools/lunar_years.py: do not edit.", ""]
    out.append("/// The lunar years from 1900 on, each 12 months, 13 with a leap one, in order from the lowest bit: set where a month")
    out.append("/// has 30 days, not 29. Above them, from bit 13, the number of the month the leap one repeats, 0 for none.")
    out.append(f"pub(super) const YEARS: [u32; {len(table)}] = [")
    values = [f"0x{packed(table[y]):05X}," for y in table]
    out += ["    " + " ".join(values[i:i + 10]) for i in range(0, len(values), 10)]
    return "\n".join(out + ["];"])


NUMBERS = "正月 二月 三月 四月 五月 六月 七月 八月 九月 十月 十一月 十二月".split()
DAYS = [tens + ones for tens in ("初", "十", "廿") for ones in "一二三四五六七八九"]
DAYS = DAYS[:9] + ["初十"] + DAYS[9:18] + ["二十"] + DAYS[18:] + ["三十"]


def check(table, folder):
    starts = [m for months in table.values() for m in months]
    firsts, months, wrong = [m[0] for m in starts], set(), []
    for year in range(1901, LAST + 1):
        text = (Path(folder) / f"T{year}c.txt").read_text("utf-8-sig")
        rows = re.findall(r"^(\d{4})年(\d+)月(\d+)日\s+(\S+)", text, re.M)
        assert len(rows) == (date(year + 1, 1, 1) - date(year, 1, 1)).days, year
        for y, m, d, theirs in rows:
            on = date(int(y), int(m), int(d))
            i = bisect_right(firsts, on) - 1
            if i < 0:
                continue
            first, number, leap, _ = starts[i]
            months.add(first)
            ours = DAYS[(on - first).days] if on != first else ("閏" if leap else "") + NUMBERS[number - 1]
            if ours != theirs:
                wrong.append((on, f"{on} {ours}, theirs {theirs}"))
    print(f"{len(months)} months compared, {len(wrong)} days differ")
    for (before, _), (on, said) in zip([(date.min, "")] + wrong, wrong):
        if on - before > timedelta(1):
            print(f"  from {said}")


def main():
    moons, terms = sky(sys.argv[1])
    table = years([ISSUED.get(d, d) for d in moons], terms)
    if sys.argv[2:3] == ["--check"]:
        check(table, sys.argv[3])
    else:
        print(written(table))


if __name__ == "__main__":
    main()
