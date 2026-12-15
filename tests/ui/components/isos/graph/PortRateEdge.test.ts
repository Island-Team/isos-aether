import { describe, expect, it } from "vitest";
import { rateDotPositions } from "@/components/isos/graph/PortRateEdge";

describe("rateDotPositions", () => {
  const gaps = (output: number, input: number) => {
    const dots = rateDotPositions(100, output, input);
    return dots.slice(1).map((dot, index) => dot - dots[index]);
  };

  it("omits dots when rates are missing or zero", () => {
    expect(rateDotPositions(100)).toEqual([]);
    expect(rateDotPositions(100, 0, 0)).toEqual([]);
    expect(rateDotPositions(100, undefined, 0)).toEqual([]);
  });

  it("uses uniform spacing when only one measured rate is available", () => {
    expect(rateDotPositions(100, undefined, 4)).toEqual(
      rateDotPositions(100, 4),
    );
    expect(rateDotPositions(100, 4)).toEqual(rateDotPositions(100, 4, 4));
  });

  it("adds more dots to a longer wire at the same rate", () => {
    const short = rateDotPositions(100, 1, 1);
    const long = rateDotPositions(200, 1, 1);
    expect(long.length).toBeGreaterThan(short.length);
    expect(Math.abs(long.length - short.length * 2)).toBeLessThanOrEqual(1);
    expect(long.slice(0, short.length)).toEqual(short);
  });

  it("moves toward denser dots at the faster endpoint", () => {
    const fasterTarget = gaps(0, 30);
    const fasterSource = gaps(30, 0);
    expect(fasterTarget[0]).toBeGreaterThan(fasterTarget.at(-1)!);
    expect(fasterSource[0]).toBeLessThan(fasterSource.at(-1)!);
    expect(rateDotPositions(100, 0, 30)[0]).toBeGreaterThan(
      rateDotPositions(100, 30, 30)[0],
    );
  });
});
