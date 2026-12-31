import fs from "node:fs";
import path from "node:path";

const RATE = 48_000;
const MEASURED_RATE = 44_100;
const MEASURED_LENGTH = 128;
const HEAD_SAMPLES = 12.245;
const HEAD_CORNER_HZ = 1_248;
const RADIANS = Math.PI / 180;
const BANDS = [
  400, 700, 1_000, 1_500, 2_000, 2_700, 3_500, 4_500, 5_500, 6_500, 7_500, 8_500, 9_500, 11_000,
  13_000, 15_000,
];
const BAND_STEPS = [-3, -2, -1, 0, 1, 2, 3].map((step) => 2 ** (step / 20));
const FITTED_ELEVATIONS = [-40, -20, 0, 20, 40, 60, 90];
const SHOWN = [[0, 0], [0, 180], [40, 0], [90, 0], [-40, 0], [-40, 180], [0, 90], [0, 60], [0, 120]];
const PAIRS = [
  { one: [0, 0], other: [0, 180], weight: 0.25 },
  { one: [40, 0], other: [-40, 0], weight: 0.12 },
  { one: [40, 180], other: [-40, 180], weight: 0.1 },
  { one: [90, 0], other: [0, 0], weight: 0.1 },
];

const START = {
  reflections: [
    [-0.647, 5.572, -0.285, -3.058],
    [-0.121, 8.288, -2.414, 2.238],
    [0.404, 5.587, -1.589, -3.525],
  ],
  corners: [1_861, 12_995],
  veils: [
    [0.524, -0.008, -0.053, 0.069, 0.073],
    [-0.648, -0.756, -0.188, -0.064, -0.405],
  ],
  brightness: [0.9, 0.931, 0.091],
  decibels: [1.969],
};
const SPREAD = {
  reflections: [0.2, 1.5, 1, 1],
  corners: [400, 1_000],
  veils: [0.2, 0.2, 0.2, 0.2, 0.2],
  brightness: [0.15, 0.15, 0.1],
  decibels: [1],
};

const decibels = (power) => 10 * Math.log10(power + 1e-9);

function* measurements(folder) {
  for (const name of fs.readdirSync(folder)) {
    const elevation = name.match(/^elev(-?\d+)$/)?.[1];
    if (elevation === undefined) continue;
    for (const file of fs.readdirSync(path.join(folder, name))) {
      const azimuth = file.match(/e(\d{3})a\.dat$/)?.[1];
      if (azimuth === undefined) continue;
      const bytes = fs.readFileSync(path.join(folder, name, file));
      yield { elevation: Number(elevation), azimuth: Number(azimuth), bytes };
    }
  }
}

function measuredPower(bytes, channel) {
  return BANDS.map((band) => {
    let power = 0;
    for (const step of BAND_STEPS) {
      let [real, imaginary] = [0, 0];
      for (let index = 0; index < MEASURED_LENGTH; index += 1) {
        const value = bytes.readInt16BE(4 * index + 2 * channel) / 32_768;
        const turn = (2 * Math.PI * band * step * index) / MEASURED_RATE;
        real += value * Math.cos(turn);
        imaginary -= value * Math.sin(turn);
      }
      power += real * real + imaginary * imaginary;
    }
    return power / BAND_STEPS.length;
  });
}

function readEars(folder) {
  const files = [...measurements(folder)];
  if (files.length === 0) throw new Error(`no elev*/H*.dat files in ${folder}`);
  const ears = [];
  const total = BANDS.map(() => 0);
  let weights = 0;
  for (const { elevation, azimuth, bytes } of files) {
    const level = Math.cos(elevation * RADIANS);
    const right = level * Math.sin(azimuth * RADIANS);
    const around = files.filter((file) => file.elevation === elevation).length;
    const weight = elevation === 90 ? 0.004 : level / around;
    for (const [channel, towards] of [[1, right], [0, -right]]) {
      const power = measuredPower(bytes, channel);
      power.forEach((value, index) => (total[index] += (weight * value) / 2));
      const ahead = level * Math.cos(azimuth * RADIANS);
      const up = Math.sin(elevation * RADIANS);
      ears.push({ elevation, azimuth, ahead, up, towards, power });
    }
    weights += weight;
  }
  for (const ear of ears) {
    ear.levels = ear.power.map((value, index) => decibels((value * weights) / total[index]));
    const isMiddle = ear.azimuth % 180 === 0 || ear.elevation === 90;
    ear.weight = isMiddle ? 8 : 1;
  }
  return ears.filter(
    (ear) => FITTED_ELEVATIONS.includes(ear.elevation) && ear.azimuth % 30 === 0,
  );
}

function onePole(corner, turn) {
  const speed = 1 - Math.exp((-2 * Math.PI * corner) / RATE);
  const real = 1 - (1 - speed) * Math.cos(turn);
  const imaginary = (1 - speed) * Math.sin(turn);
  const scale = speed / (real * real + imaginary * imaginary);
  return [real * scale, -imaginary * scale];
}

function levelsOfTheModel(model, { ahead, up, towards }) {
  const parts = [1, ahead, up, ahead * ahead, up * up];
  const shares = model.veils.map((veil) =>
    veil.reduce((sum, value, index) => sum + value * parts[index], 0),
  );
  const lags = model.reflections.map(([, lag, byAhead, byUp]) =>
    Math.max(0, lag + byAhead * ahead + byUp * up),
  );
  const [front, side, both] = model.brightness;
  const brightness = front + side * towards + both * towards * towards;
  const way = HEAD_SAMPLES * (towards >= 0 ? 1 - towards : 1 + Math.asin(Math.min(1, -towards)));
  const between = way - Math.floor(way);
  return BANDS.map((band) => {
    let power = 0;
    for (const step of BAND_STEPS) {
      const turn = (2 * Math.PI * band * step) / RATE;
      let [real, imaginary] = [1, 0];
      model.reflections.forEach(([strength], index) => {
        const whole = Math.floor(lags[index]);
        const part = lags[index] - whole;
        const mix = (wave) => (1 - part) * wave(turn * whole) + part * wave(turn * (whole + 1));
        real += strength * mix(Math.cos);
        imaginary -= strength * mix(Math.sin);
      });
      let [veilReal, veilImaginary] = [1, 0];
      shares.forEach((share, index) => {
        const pole = onePole(model.corners[index], turn);
        veilReal += share * (pole[0] - 1);
        veilImaginary += share * pole[1];
      });
      const shadow = onePole(HEAD_CORNER_HZ, turn);
      const headReal = brightness + (1 - brightness) * shadow[0];
      const headImaginary = (1 - brightness) * shadow[1];
      const readBetween = 1 - 2 * between * (1 - between) * (1 - Math.cos(turn));
      power +=
        readBetween *
        (real * real + imaginary * imaginary) *
        (veilReal * veilReal + veilImaginary * veilImaginary) *
        (headReal * headReal + headImaginary * headImaginary);
    }
    return decibels(power / BAND_STEPS.length) + model.decibels[0];
  });
}

function outOfBounds(model) {
  let sum = 0;
  let over = 0;
  for (const [strength, lag, byAhead, byUp] of model.reflections) {
    sum += Math.abs(strength);
    over += 5 * Math.max(0, 0.5 - (lag - Math.hypot(byAhead, byUp)));
  }
  over += 30 * Math.max(0, sum - 1.6);
  const [low, high] = model.corners;
  over += low < 800 || low > 6_000 || high < 5_000 || high > 13_000 ? 50 : 0;
  const [front, side, both] = model.brightness;
  for (const towards of [-1, -0.7, -0.4]) {
    over += 50 * Math.max(0, 0.06 - (front + side * towards + both * towards * towards));
  }
  return over;
}

function mistake(model, ears) {
  let [sum, count] = [0, 0];
  const known = new Map();
  for (const ear of ears) {
    const levels = levelsOfTheModel(model, ear);
    known.set(`${ear.elevation},${ear.azimuth}`, { measured: ear.levels, levels });
    ear.levels.forEach((level, index) => {
      const away = Math.abs(levels[index] - level);
      sum += ear.weight * (away > 8 ? 16 * away - 64 : away * away);
      count += ear.weight;
    });
  }
  let pairs = 0;
  for (const { one, other, weight } of PAIRS) {
    const [a, b] = [known.get(String(one)), known.get(String(other))];
    BANDS.forEach((_, index) => {
      const measured = Math.max(-9, Math.min(9, a.measured[index] - b.measured[index]));
      const away = measured - (a.levels[index] - b.levels[index]);
      pairs += (weight * away * away) / BANDS.length;
    });
  }
  return sum / count + pairs + outOfBounds(model);
}

function moved(model, share) {
  const gauss = () =>
    Math.sqrt(-2 * Math.log(1 - Math.random())) * Math.cos(2 * Math.PI * Math.random());
  const next = structuredClone(model);
  const rows = [
    ...next.reflections.map((row) => [row, SPREAD.reflections]),
    [next.corners, SPREAD.corners],
    ...next.veils.map((row) => [row, SPREAD.veils]),
    [next.brightness, SPREAD.brightness],
    [next.decibels, SPREAD.decibels],
  ];
  for (let change = Math.ceil(Math.random() * 3); change > 0; change -= 1) {
    const [row, spread] = rows[Math.floor(Math.random() * rows.length)];
    const index = Math.floor(Math.random() * row.length);
    row[index] += gauss() * spread[index] * share;
  }
  return next;
}

function fitted(ears, seconds) {
  const until = Date.now() + seconds * 1_000;
  let [model, share, failed] = [START, 0.3, 0];
  let away = mistake(model, ears);
  console.log(`mistake of the numbers in ears.rs: ${away.toFixed(2)}`);
  while (Date.now() < until && share > 0.002) {
    const next = moved(model, share);
    const now = mistake(next, ears);
    failed += 1;
    if (now < away) [model, away, failed] = [next, now, 0];
    if (failed > 150) [share, failed] = [share * 0.6, 0];
  }
  if (seconds > 0) {
    console.log(`mistake after ${seconds} s: ${away.toFixed(2)}`);
    console.log(JSON.stringify(model, (_, value) => (value.toFixed ? +value.toFixed(3) : value), 1));
  }
  return model;
}

function show(model, ears) {
  const row = (name, values) => console.log(name.padEnd(24) + values.map((it) => it.padStart(6)).join(""));
  row("dB against all round", BANDS.map(String));
  for (const [elevation, azimuth] of SHOWN) {
    const sides = ears.filter((ear) => ear.elevation === elevation && ear.azimuth === azimuth);
    sides.slice(0, azimuth % 180 === 0 ? 1 : 2).forEach((ear, index) => {
      const name = `${elevation} up, ${azimuth} round${index ? ", far" : ""}`;
      row(name, ear.levels.map((it) => it.toFixed(1)));
      row("  the model", levelsOfTheModel(model, ear).map((it) => it.toFixed(1)));
    });
  }
}

const [folder, seconds = "0"] = process.argv.slice(2);
if (!folder) {
  console.error("node tools/ear_fit/ear_fit.mjs <the compact folder of MIT KEMAR> [seconds to fit]");
  process.exit(2);
}
const ears = readEars(folder);
show(fitted(ears, Number(seconds)), ears);
