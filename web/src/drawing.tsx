// One line drawing per kind of product, varied by the product's data. DESIGN.md,
// section Drawings, holds the rules: a 200 x 200 canvas, the object standing on
// y=180, a 2.2 outline in the text colour and flat fills.

import type { ComponentChildren } from "preact";
import "./drawing.css";

type Props = {
  /** Its last word is the kind of the product. */
  slug: string;
  name: string;
  /** The product's and, where one is chosen, the variant's. */
  attributes?: Record<string, unknown> | null;
};

const COLOURS = ["black", "blue", "green", "grey", "red"];
const MATERIALS = ["oak", "steel", "ceramic", "glass", "wool"];
const COVERS = 6;

/** What a material looks like, drawn from `x`, `y` on the filled part. */
function Grain({ material, x, y }: { material: string; x: number; y: number }) {
  if (material === "glass") return <path d={`M${x} ${y + 18}l14-18M${x + 6} ${y + 26}l8-10`} />;
  if (material === "oak") return <path d={`M${x} ${y}c8-4 14 4 24 0M${x + 4} ${y + 9}c6-3 10 3 18 0`} />;
  return null;
}

// --- electronics: the screen's size in inches sets how large the object is ---

function Tablet({ inches }: { inches: number }) {
  const w = inches * 9;
  const h = w * 1.36;
  const x = 100 - w / 2;
  const y = 180 - h;
  return (
    <>
      <path class="metal" d={`M${x + 8} ${y}h${w - 16}q8 0 8 8v${h - 16}q0 8-8 8h${16 - w}q-8 0-8-8v${16 - h}q0-8 8-8Z`} />
      <path class="screen" d={`M${x + 9} ${y + 13}h${w - 18}v${h - 28}h${18 - w}Z`} />
      <path d={`M100 ${y + 6.5}h.1M88 ${180 - 7}h24M${x + 20} ${y + 30}h${w * 0.4}M${x + 20} ${y + 42}h${w * 0.55}M${x + 20} ${y + 54}h${w * 0.3}`} />
    </>
  );
}

function Monitor({ inches }: { inches: number }) {
  const w = inches * 5.3;
  const h = w * 0.6;
  const x = 100 - w / 2;
  const y = 148 - h;
  return (
    <>
      <path class="metal" d="M90 148h20l4 24H86Z" />
      <path class="metal" d="M66 180c0-6 8-8 14-8h40c6 0 14 2 14 8Z" />
      <path class="metal" d={`M${x} ${y}h${w}v${h}h${-w}Z`} />
      <path class="screen" d={`M${x + 7} ${y + 7}h${w - 14}v${h - 20}h${14 - w}Z`} />
      <path d={`M100 ${148 - 6.5}h.1M${x + 18} ${y + 22}h${w * 0.3}M${x + 18} ${y + 34}h${w * 0.45}M${x + 18} ${y + 46}h${w * 0.2}`} />
    </>
  );
}

function Laptop({ inches }: { inches: number }) {
  const w = inches * 9.6;
  const h = w * 0.66;
  const x = 100 - w / 2;
  const y = 158 - h;
  return (
    <>
      <path class="metal" d={`M${x} ${y}h${w}v${h}h${-w}Z`} />
      <path class="screen" d={`M${x + 8} ${y + 8}h${w - 16}v${h - 16}h${16 - w}Z`} />
      <path class="metal" d={`M${x} 158h${w}l22 16q0 6-10 6H${x - 12}q-10 0-10-6Z`} />
      <path d={`M${x - 22} 174h${w + 44}M${x + 4} 164h${w - 8}M86 169.5h28M${x + 20} ${y + 24}h${w * 0.3}M${x + 20} ${y + 36}h${w * 0.48}M${x + 20} ${y + 48}h${w * 0.2}`} />
    </>
  );
}

function Television({ inches }: { inches: number }) {
  const w = inches * 3.2;
  const h = w * 0.58;
  const x = 100 - w / 2;
  const y = 164 - h;
  return (
    <>
      <path d={`M${x + 22} 164l-10 16M${x + w - 22} 164l10 16`} />
      <path class="metal" d={`M${x} ${y}h${w}v${h}h${-w}Z`} />
      <path class="screen" d={`M${x + 5} ${y + 5}h${w - 10}v${h - 13}h${10 - w}Z`} />
      <path d={`M100 ${164 - 4}h.1M${x + 16} ${y + 34}l20-20M${x + 26} ${y + 40}l26-26`} />
    </>
  );
}

const SCREENS = {
  tablet: { draw: Tablet, inches: 11, min: 8, max: 13 },
  monitor: { draw: Monitor, inches: 27, min: 20, max: 34 },
  laptop: { draw: Laptop, inches: 14, min: 10, max: 16 },
  television: { draw: Television, inches: 55, min: 32, max: 60 },
};

function Projector() {
  return (
    <>
      <path d="M46 168v12M154 168v12M38 180h16M146 180h16" />
      <path class="metal" d="M28 106l16-22h112l16 22Z" />
      <path class="metal" d="M28 106h144v56q0 6-8 6H36q-8 0-8-6Z" />
      <circle class="linen" cx="72" cy="137" r="25" />
      <circle class="screen" cx="72" cy="137" r="15" />
      <path d="M66 132q3-4 8-4M118 126h38M118 137h38M118 148h38M66 95h16M94 95h.1M106 95h.1" />
    </>
  );
}

// --- clothing: the fill is the variant's colour ---

function Sweater() {
  return (
    <>
      <path fill="var(--fill)" d="M76 40 50 50 34 76 20 154l24 5 16-62v83h80V97l16 62 24-5-14-78-16-26-26-10c-4 10-13 15-24 15S80 50 76 40Z" />
      <path d="M76 40c2 16 11 23 24 23s22-7 24-23M60 166h80M22.500 143l24 5M177.500 143l-24 5M68 166v14M80 166v14M92 166v14M104 166v14M116 166v14M128 166v14M60 97V76M140 97V76" />
      <path d="M90 74c12 12-12 16 0 28s-12 16 0 28-4 20 0 28M110 74c-12 12 12 16 0 28s12 16 0 28 4 20 0 28" />
    </>
  );
}

function Shirt() {
  return (
    <>
      <path fill="var(--fill)" d="M72 46 46 56 22 102l24 12 10-18v84h88V96l10 18 24-12-24-46-26-10c-6 10-16 15-28 15S78 56 72 46Z" />
      <path d="M72 46l14 24 14-9 14 9 14-24M100 61v119M56 96V80M144 96V80M28.500 89.500 52 102M171.500 89.500 148 102M115 92h18v20l-9 6-9-6Z" />
      <path stroke-width="3.5" d="M106 82h.1M106 106h.1M106 130h.1M106 154h.1" />
    </>
  );
}

function Trousers() {
  return (
    <>
      <path fill="var(--fill)" d="M62 24h76l14 156h-36l-16-104-16 104H48Z" />
      <path d="M61 40h78M80 24v16M120 24v16M100 40v36M100 40c10 6 10 24 0 30M62 42c2 14 10 22 22 22M138 42c-2 14-10 22-22 22M49.500 166h36M114.500 166h36M74 78l-9 88M126 78l9 88" />
      <path stroke-width="3.5" d="M100 32h.1" />
    </>
  );
}

function Jacket() {
  return (
    <>
      <path fill="var(--fill)" d="M74 40 48 52 34 80 20 156l24 5 14-58v77h84v-77l14 58 24-5-14-76-14-28-26-12Z" />
      <path fill="var(--fill)" d="M74 40l8-12h36l8 12-26 24Z" />
      <path d="M100 64v116M58 166h84M23 141l24 5M177 141l-24 5M58 103V84M142 103V84M68 134l20-6M132 134l-20-6M68 134v14M132 134v14M94 76h6M94 90h6M94 104h6M94 118h6M94 132h6M94 146h6" />
    </>
  );
}

function Parka() {
  return (
    <>
      <path fill="var(--fill)" d="M70 52 50 62 38 92 24 150l24 6 12-46-8 70h96l-8-70 12 46 24-6-14-58-12-30-20-10Z" />
      <path fill="var(--fill)" d="M66 58c0-30 14-44 34-44s34 14 34 44c-8 8-20 12-34 12S74 66 66 58Z" />
      <path class="linen" d="M76 54c0-20 10-30 24-30s24 10 24 30c-6 6-15 9-24 9s-18-3-24-9Z" />
      <path d="M84 52c0-12 7-19 16-19s16 7 16 19M100 70v110M57 120h86M62 140h24v22H62ZM114 140h24v22h-24ZM62 147h24M114 147h24M90 72v20M110 72v26M28 137l23 6M172 137l-23 6" />
      <path stroke-width="4" d="M92 108h16M92 132h16M92 156h16" />
    </>
  );
}

const CLOTHES = { sweater: Sweater, shirt: Shirt, trousers: Trousers, jacket: Jacket, parka: Parka };

// --- home: the fill is the material ---

function Chair({ material }: { material: string }) {
  return (
    <>
      <path fill="var(--fill)" d="M60 36c24-10 56-10 80 0l-3 28c-24-8-50-8-74 0Z" />
      <path d="M66 62l2 54M134 62l-2 54M88 58v58M112 58v58M52 132l-8 48M148 132l8 48M70 132l-2 34M130 132l2 34M48 158h104" />
      <path fill="var(--fill)" d="M50 116h100l8 16H42Z" />
      <Grain material={material} x={88} y={42} />
    </>
  );
}

function Kettle({ material }: { material: string }) {
  return (
    <>
      <path fill="var(--fill)" d="M62 66 30 56l24 38Z" />
      <path fill="var(--fill)" d="M62 60h70l12 104q2 10-9 10H59q-10 0-9-10Z" />
      <path fill="var(--fill)" d="M62 60c0-14 16-22 35-22s35 8 35 22Z" />
      <path d="M88 38.500V29h18v9.500M134 76c30-2 40 14 34 40-4 18-14 28-30 30M135 90c17 0 21 9 18 22-2 10-8 16-17 18M54 162h86M72 82v62M48 180h98M58 174v6M136 174v6" />
      <Grain material={material} x={98} y={94} />
    </>
  );
}

function Shelf({ material }: { material: string }) {
  return (
    <>
      <path d="M50 168v12M150 168v12" />
      <path fill="var(--fill)" d="M44 26h10v142H44ZM146 26h10v142h-10Z" />
      <path fill="var(--fill)" d="M40 22h120v10H40ZM54 72h92v9H54ZM54 118h92v9H54ZM54 159h92v9H54Z" />
      <path stroke-width="3.5" d="M49 76.5h.1M151 76.5h.1M49 122.5h.1M151 122.5h.1M49 163.5h.1M151 163.5h.1" />
      {/* The top board is too thin for the grain of the other things. */}
      {material === "glass" && <path d="M66 29l4-4M74 29l4-4" />}
      {material === "oak" && <path d="M64 27c6-3 12 3 20 0M108 27c6-3 12 3 20 0" />}
    </>
  );
}

function Rug() {
  return (
    <>
      <path fill="var(--fill)" d="M46 108h108l32 62H14Z" />
      <path d="M55 116h90l24 46H31ZM100 122l30 17-30 17-30-17ZM100 131l15 8-15 8-15-8Z" />
      <path d="M14 170l-3 10M30 170l-2 10M46 170l-2 10M62 170l-1 10M78 170v10M94 170v10M110 170v10M126 170v10M142 170l1 10M158 170l2 10M174 170l2 10M186 170l3 10M46 108l-2-8M64 108l-1-8M82 108v-8M100 108v-8M118 108v-8M136 108l1-8M154 108l2-8" />
    </>
  );
}

function Lamp({ material }: { material: string }) {
  return (
    <>
      <path d="M100 96v14" />
      <path class="linen" d="M64 28h72l30 68H34Z" />
      <path d="M76 28 58 96M100 28v68M124 28l18 68" />
      <path fill="var(--fill)" d="M86 110h28c2 8 22 20 22 40 0 14-10 24-18 26H82c-8-2-18-12-18-26 0-20 20-32 22-40Z" />
      <path d="M70 142c20 8 40 8 60 0M74 180h52M82 176v4M118 176v4" />
      <Grain material={material} x={88} y={117} />
    </>
  );
}

const HOMEWARE = { chair: Chair, kettle: Kettle, shelf: Shelf, rug: Rug, lamp: Lamp };

// --- books: a cover made of the title and the author ---

/** A line of cover text, squeezed when it would not fit `room`. */
function Line({ x, y, size, room, text, author }: { x: number; y: number; size: number; room: number; text: string; author?: boolean }) {
  // 0.9 of the size is about what a wide word in Besley 800 capitals takes a letter.
  const fit = text.length * size * (author ? 0.52 : 0.9) > room;
  return (
    <text class={author ? "author" : undefined} x={x} y={y} font-size={size} textLength={fit ? room : undefined} lengthAdjust={fit ? "spacingAndGlyphs" : undefined}>
      {text}
    </text>
  );
}

/** The paper label: the title word by word, the author under it. */
function Label({ x, y, title, author }: { x: number; y: number; title: string; author: string }) {
  const words = title.toUpperCase().split(" ");
  const lines = words.length > 2 ? [words.slice(0, -1).join(" "), words[words.length - 1]] : words;
  return (
    <>
      <path class="linen" d={`M${x - 38} ${y}h76v54h-76Z`} />
      {lines.map((word, i) => (
        <Line x={x} y={y + 17 + 14 * i} size={10.5} room={68} text={word} />
      ))}
      {author && <Line x={x} y={y + 47} size={8.5} room={68} text={author} author />}
    </>
  );
}

type Cover = { title: string; author: string };

function Atlas(cover: Cover) {
  return (
    <>
      <path fill="var(--fill)" d="M42 16h124v164H42q-10 0-10-10V26q0-10 10-10Z" />
      <path d="M46 16v152M32 170q0-6 10-6h124M42 172h124" />
      <Label x={106} y={30} {...cover} />
      <circle class="screen" cx="106" cy="126" r="29" />
      <path d="M77 126h58M106 97v58M106 97c-20 16-20 42 0 58M106 97c20 16 20 42 0 58M82 110q24 7 48 0M82 142q24-7 48 0" />
    </>
  );
}

function Almanac(cover: Cover) {
  return (
    <>
      <path fill="var(--fill)" d="M58 30h90v150H58q-10 0-10-10V40q0-10 10-10Z" />
      <path d="M62 30v138M48 170q0-6 10-6h90M58 172h90" />
      <path class="linen" d="M128 164h12v16l-6-6-6 6Z" />
      <Label x={105} y={42} {...cover} />
      <circle class="linen" cx="90" cy="130" r="11" />
      <path d="M90 112v-5M90 148v5M72 130h-5M108 130h5M77 117l-4-4M103 143l4 4M77 143l-4 4M103 117l4-4" />
      <path class="linen" d="M130 112c-14 2-18 30 2 34-20 8-34-10-28-24 4-9 15-13 26-10Z" />
    </>
  );
}

function Chronicle(cover: Cover) {
  return (
    <>
      <path class="linen" d="M150 28l10 6v142l-10 4Z" />
      <path fill="var(--fill)" d="M48 24h102v156H48q-8 0-8-10V34q0-10 8-10Z" />
      <path d="M64 24v156M40 48h24M40 56h24M40 100h24M40 108h24M40 152h24M40 160h24M155 34v138M136 24l14 14M136 180l14-14" />
      <Label x={104} y={48} {...cover} />
      <path d="M78 122h56M84 130h44M90 138h32" />
      <path class="metal" d="M145 100h23v18h-23Z" />
      <path stroke-width="3.5" d="M156 109h.1" />
    </>
  );
}

function Stories(cover: Cover) {
  return (
    <>
      <path fill="var(--fill)" d="M56 28h96v152H56q-12 0-12-12V40q0-12 12-12Z" />
      <path d="M62 28v138M44 168q0-10 12-10h96M56 170h96" />
      <Label x={107} y={46} {...cover} />
      <path d="M76 124c8-7 16-7 24 0s16 7 24 0 10-5 14-2M76 138c8-7 16-7 24 0s16 7 24 0 10-5 14-2" />
    </>
  );
}

function Handbook(cover: Cover) {
  return (
    <>
      <path class="linen" d="M146 62h14v16h-14ZM146 84h14v16h-14ZM146 106h14v16h-14Z" />
      <path fill="var(--fill)" d="M58 44h88q4 0 4 4v128q0 4-4 4H58Z" />
      <path d="M50 56h16M50 72h16M50 88h16M50 104h16M50 120h16M50 136h16M50 152h16M50 168h16" />
      <Label x={108} y={58} {...cover} />
      <path d="M78 132h8v8h-8ZM96 136h42M78 150h8v8h-8ZM96 154h34" />
    </>
  );
}

const BOOKS = { atlas: Atlas, almanac: Almanac, chronicle: Chronicle, stories: Stories, handbook: Handbook };

// --- the drawing of one product ---

/** The same title gives the same cover everywhere, also where the author is not known. */
function cover(title: string) {
  let hash = 0;
  for (const char of title) hash = (Math.imul(hash, 31) + char.charCodeAt(0)) >>> 0;
  return `cover${(hash % COVERS) + 1}`;
}

const known = (value: unknown, list: string[]) => (typeof value === "string" && list.includes(value) ? value : "");

const has = <T extends object>(kinds: T, kind: string): kind is string & keyof T => Object.hasOwn(kinds, kind);

/** Nothing for a kind that has no drawing. */
export function Drawing({ slug, name, attributes }: Props) {
  const kind = slug.slice(slug.lastIndexOf("-") + 1);
  const data = attributes ?? {};
  let alt = `Drawing of ${name}`;
  let fill = "steel";
  let drawing: ComponentChildren;
  if (kind === "projector") {
    drawing = <Projector />;
  } else if (has(SCREENS, kind)) {
    const { draw: Screen, inches, min, max } = SCREENS[kind];
    const size = Number(data.screen_size);
    // Outside these the object leaves the canvas or its screen gets too small for its lines.
    drawing = <Screen inches={size > 0 ? Math.min(Math.max(size, min), max) : inches} />;
  } else if (has(CLOTHES, kind)) {
    const colour = known(data.color, COLOURS);
    const Garment = CLOTHES[kind];
    fill = colour || "undyed";
    if (colour) alt += `, ${colour}`;
    drawing = <Garment />;
  } else if (has(HOMEWARE, kind)) {
    const material = known(data.material, MATERIALS);
    const Thing = HOMEWARE[kind];
    fill = material || "undyed";
    drawing = <Thing material={material} />;
  } else if (has(BOOKS, kind)) {
    const author = typeof data.author === "string" ? data.author : "";
    const Book = BOOKS[kind];
    fill = cover(name);
    alt = `Drawing of the book ${name}${author && ` by ${author}`}`;
    drawing = <Book title={name} author={author} />;
  } else {
    return null;
  }
  return (
    <svg class={`drawing f-${fill}`} viewBox="0 0 200 200" role="img" aria-label={alt} fill="none" stroke="currentColor" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round">
      {drawing}
    </svg>
  );
}
