// @vitest-environment jsdom
import React, { act } from "react";
import { createRoot } from "react-dom/client";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import {
  StructuredText,
  StructuredValue,
} from "@/components/ui/StructuredValue";

it("displays field names, typed values and JSON blocks while preserving prose", () => {
  const json = '{"filters":[false],"label":"","state":null}';
  const preview = renderToStaticMarkup(
    <StructuredValue value={JSON.parse(json)} />,
  );
  expect(preview).toContain("<dt>filters</dt>");
  expect(preview).toContain("Empty string");
  expect(preview).toContain("null");
  expect(renderToStaticMarkup(<StructuredText text={json} />)).toBe(preview);
  expect(
    renderToStaticMarkup(
      <StructuredText text={"Result\n```json\n" + json + "\n```"} />,
    ),
  ).toBe("Result\n" + preview);
  expect(
    renderToStaticMarkup(<StructuredText text="[info] Worker ready" />),
  ).toBe("[info] Worker ready");
});

it("discloses a nested list and progressively shows additional values", async () => {
  const container = document.createElement("div");
  const root = createRoot(container);
  try {
    await act(async () =>
      root.render(
        <StructuredValue
          value={{ fields: Array.from({ length: 10 }, (_, i) => i) }}
        />,
      ),
    );
    const branch = container.querySelector("details")!;
    expect(branch.textContent).toBe("10 items");
    await act(async () => {
      branch.open = true;
      branch.dispatchEvent(new Event("toggle"));
    });
    expect(branch.querySelectorAll("li")).toHaveLength(6);
    await act(async () => branch.querySelector("button")!.click());
    expect(branch.querySelectorAll("li")).toHaveLength(10);
    expect(branch.querySelector("pre")).toBeNull();
  } finally {
    await act(async () => root.unmount());
  }
});
