import { describe, expect, it } from "vitest";
import { agoParts, nextAgoDelay } from "../ago";

const S = 1000;
const MIN = 60 * S;
const H = 60 * MIN;

describe("agoParts", () => {
  it.each([
    [-5 * S, "s", 0],
    [-400, "s", 0],
    [0, "s", 0],
    [499, "s", 0],
    [500, "s", 1],
    [59 * S, "s", 59],
    [59 * S + 499, "s", 59],
    [59 * S + 500, "min", 1],
    [60 * S, "min", 1],
    [89 * S, "min", 1],
    [89 * S + 500, "min", 2],
    [90 * S, "min", 2],
    [59 * MIN + 29 * S, "min", 59],
    [59 * MIN + 30 * S, "h", 1],
    [89 * MIN + 29 * S, "h", 1],
    [89 * MIN + 30 * S, "h", 2],
    [2 * H + 10 * MIN, "h", 2],
    [2 * H + 29 * MIN + 30 * S, "h", 3],
    [30 * H, "h", 30],
  ])("%i ms → %s %i", (elapsed, unit, n) => {
    expect(agoParts(elapsed)).toEqual({ unit, n });
  });
});

describe("nextAgoDelay", () => {
  it.each([
    ["0 s", 0, S],
    ["59 s (pasa a «hace 1 min»)", 59 * S, S],
    ["60 s", 60 * S, 30 * S],
    ["89 s (a los 90 s, «hace 2 min»)", 89 * S, S],
    ["90 s (a los 150 s, «hace 3 min»)", 90 * S, 60 * S],
    ["59 min 29 s (pasa a «hace 1 h»)", 59 * MIN + 29 * S, S],
    ["59 min 30 s (a la 1 h 29 min 30 s, «hace 2 h»)", 59 * MIN + 30 * S, 30 * MIN],
    ["2 h 10 min (a las 2 h 30 min, «hace 3 h»)", 2 * H + 10 * MIN, 20 * MIN],
    ["-5 s (reloj adelantado: espera a «hace 1 s»)", -5 * S, 6 * S],
    ["-0,4 s", -400, S],
  ])("%s", (_, elapsed, delay) => {
    expect(nextAgoDelay(elapsed)).toBe(delay);
  });

  /** El texto que sigue a `p` en el tiempo. */
  const successor = ({ unit, n }: ReturnType<typeof agoParts>) =>
    unit === "s" ? (n < 59 ? { unit, n: n + 1 } : { unit: "min", n: 1 }) : unit === "min" ? (n < 59 ? { unit, n: n + 1 } : { unit: "h", n: 1 }) : { unit, n: n + 1 };

  it("cada tic llega al texto siguiente: ni antes de que cambie ni saltándose ninguno", () => {
    const samples: number[] = [];
    for (let ms = -3 * S; ms < 3 * H; ms += 7_919) samples.push(ms);
    for (const base of [0, 59 * S, 89 * S, 90 * S, 59 * MIN + 29 * S, 59 * MIN + 30 * S, 2 * H + 10 * MIN])
      for (const off of [-500, -499, -1, 0, 1, 250, 499]) samples.push(base + off);

    for (const ms of samples) {
      const delay = nextAgoDelay(ms);
      expect(delay, `${ms}`).toBeGreaterThan(0);
      expect(agoParts(ms + delay), `${ms}`).toEqual(successor(agoParts(ms)));
    }
  });

  it("el retraso es un múltiplo entero del segundo (o del minuto en horas), sin derivar con milisegundos sueltos", () => {
    expect(nextAgoDelay(250)).toBe(S);
    expect(nextAgoDelay(90 * S + 400)).toBe(60 * S);
    expect(nextAgoDelay(2 * H + 10 * MIN + 20 * S)).toBe(20 * MIN);
  });
});
