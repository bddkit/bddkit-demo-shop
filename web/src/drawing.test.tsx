import { readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { render } from "preact";
import { expect, test } from "vitest";
import { Drawing } from "./drawing";

type Attributes = Record<string, unknown>;

// Read from the files themselves: the tests' environment does not apply a stylesheet.
const file = (name: string) => readFileSync(`${process.cwd()}/${name}`, "utf8");
const seed = file("../seed/products.yaml");
const css = file("src/drawing.css");

const products = [...seed.matchAll(/- slug: (\S+)\n\s+category: \S+\n\s+name: "([^"]+)"/g)].map(([, slug, name]) => ({ slug, name }));
const kinds = [...new Set(products.map(({ slug }) => slug.split("-").pop()!))];
const values = (key: string) => [...new Set([...seed.matchAll(new RegExp(`\\b${key}: "?([a-z0-9]+)`, "g"))].map((m) => m[1]))];

function draw(kind: string, attributes?: Attributes | null, name = `Amber ${kind}`) {
  const root = document.createElement("div");
  render(<Drawing slug={`amber-${kind}`} name={name} attributes={attributes} />, root);
  return root.innerHTML;
}
const label = (html: string) => /aria-label="([^"]*)"/.exec(html)?.[1];
const shapes = (html: string) => html.replace(/ aria-label="[^"]*"/, "");

test("every seeded product has a drawing with its name as alternative text", () => {
  expect(products).toHaveLength(200);
  expect(kinds).toHaveLength(20);
  for (const { slug, name } of products) {
    const root = document.createElement("div");
    render(<Drawing slug={slug} name={name} />, root);
    const svg = root.querySelector("svg");
    expect(svg?.getAttribute("role"), slug).toBe("img");
    expect(svg?.getAttribute("aria-label"), slug).toContain(name);
  }
});

test("each kind is its own drawing", () => {
  expect(new Set(kinds.map((kind) => shapes(draw(kind, {}, "Same Name")))).size).toBe(20);
});

test.each(["pillow", "constructor", ""])("a product of the unknown kind %j has no drawing", (kind) => {
  expect(draw(kind)).toBe("");
});

test.each([
  ["shirt", "color", values("color")],
  ["kettle", "material", ["ceramic", "glass", "steel"]],
  ["lamp", "material", ["ceramic", "glass", "oak", "steel"]],
  ["monitor", "screen_size", [24, 27, 32]],
  ["laptop", "screen_size", [11, 14]],
  ["television", "screen_size", [32, 55]],
])("a %s varies by its %s", (kind, key, options) => {
  expect(options.length).toBeGreaterThan(1);
  expect(new Set(options.map((value) => shapes(draw(kind, { [key]: value })))).size).toBe(options.length);
});

test("a wool rug is not an undyed one", () => {
  expect(draw("rug", { material: "wool" })).not.toBe(draw("rug"));
});

test.each(["tablet", "monitor", "laptop", "television"])("a %s of any size stays on the canvas", (kind) => {
  for (const screen_size of [1, 200]) {
    const boxes = [...draw(kind, { screen_size }).matchAll(/M([\d.-]+) [\d.-]+h([\d.]+)/g)];
    expect(boxes.length).toBeGreaterThan(0);
    for (const [, x, w] of boxes) {
      // Half the outline is outside the shape.
      expect(Number(x)).toBeGreaterThanOrEqual(1.1);
      expect(Number(x) + Number(w)).toBeLessThanOrEqual(198.9);
    }
  }
});

test("an attribute that is not the kind's own changes nothing", () => {
  expect(draw("shirt", { material: "linen" })).toBe(draw("shirt"));
  expect(draw("chair", { color: "red" })).toBe(draw("chair"));
});

test("missing, null and strange values give the default drawing", () => {
  for (const kind of kinds) {
    const bare = draw(kind);
    expect(draw(kind, null), kind).toBe(bare);
    expect(draw(kind, { color: "constructor", material: 7, screen_size: "wide", author: null }), kind).toBe(bare);
  }
});

test("a book's cover prints its title and author, and keeps its colour without the author", () => {
  const full = draw("atlas", { author: "Femi Adelbrook" }, "Tundra Atlas");
  expect(label(full)).toBe("Drawing of the book Tundra Atlas by Femi Adelbrook");
  expect(full).toContain("TUNDRA");
  expect(full).toContain("Femi Adelbrook");
  const bare = draw("atlas", {}, "Tundra Atlas");
  expect(/class="drawing (\S+)"/.exec(bare)![1]).toBe(/class="drawing (\S+)"/.exec(full)![1]);
});

test("the colour of clothing is in the alternative text", () => {
  expect(label(draw("shirt", { color: "black" }, "Amber Shirt"))).toBe("Drawing of Amber Shirt, black");
  expect(label(draw("shirt", {}, "Amber Shirt"))).toBe("Drawing of Amber Shirt");
});

const blocks = css.split("@media (prefers-color-scheme: dark)");
const tokens = (block: string) => new Map([...block.matchAll(/--d-([a-z0-9]+): (#[0-9a-f]{6});/g)].map((m) => [m[1], m[2]]));
const luminance = (hex: string) =>
  [0.2126, 0.7152, 0.0722].reduce((sum, weight, i) => {
    const c = parseInt(hex.slice(1 + 2 * i, 3 + 2 * i), 16) / 255;
    return sum + weight * (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  }, 0);

test("every fill has a light and a dark value that the outline stands out on", () => {
  const [light, dark] = blocks.map(tokens);
  expect([...dark.keys()]).toEqual([...light.keys()]);
  for (const name of [...values("color"), ...values("material").filter((m) => m !== "cotton" && m !== "linen" && m !== "fleece")]) {
    expect(light.has(name), name).toBe(true);
  }
  for (const name of light.keys()) {
    // Fixed parts, set by their own classes.
    if (name === "linen" || name === "screen") continue;
    expect(css).toContain(`.f-${name} { --fill: var(--d-${name}); }`);
  }
  // `--ink` of DESIGN.md.
  for (const [theme, ink] of [[light, "#14256b"], [dark, "#e4e9ff"]] as const) {
    for (const [name, fill] of theme) {
      const [low, high] = [luminance(fill), luminance(ink)].sort((a, b) => a - b);
      expect((high + 0.05) / (low + 0.05), `${name} ${fill}`).toBeGreaterThanOrEqual(3);
    }
  }
});

test("no drawing needs what the policy refuses", () => {
  for (const kind of kinds) expect(draw(kind, { author: "Ada Verrill" })).not.toMatch(/style=|<style| id=/);
});

test("all drawings together stay under 100 KB compressed", () => {
  const all = kinds.map((kind) => draw(kind, { color: "red", material: "glass", author: "Ada Verrill" })).join("");
  const source = file("src/drawing.tsx") + css;
  expect(gzipSync(all + css).length).toBeLessThan(100_000);
  expect(gzipSync(source).length).toBeLessThan(100_000);
});
