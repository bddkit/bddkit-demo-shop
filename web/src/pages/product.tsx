import { useRef, useState } from "preact/hooks";
import { add } from "../cart";
import { bySize, price, useLoad, type Product, type Variant } from "../catalog";
import { Drawing } from "../drawing";
import { useSettled } from "../router";
import { Loading, NotFound, title, Unavailable } from "./parts";

const ROWS = [
  ["brand", "Brand"],
  ["author", "Author"],
  ["language", "Language"],
  ["pages", "Pages"],
  ["material", "Material"],
  ["dimensions", "Dimensions"],
  ["screen_size", "Screen size, inches"],
  ["warranty", "Warranty"],
];

const CHOICES = [
  ["size", "Size", "color"],
  ["color", "Colour", "size"],
];

export function ProductPage({ slug, query }: { slug: string; query: string }) {
  const { data, error, retry } = useLoad<Product>(`products/${encodeURIComponent(slug)}`);
  useSettled(Boolean(data));
  if (error?.status === 404) return <NotFound heading="No such product" />;
  if (error) return <Unavailable retry={retry} />;
  title(data?.name ?? "Loading");
  if (!data) return <Loading plates={1} />;
  return <Sheet key={data.slug} product={data} asked={new URLSearchParams(query).get("sku")} />;
}

function Sheet({ product, asked }: { product: Product; asked: string | null }) {
  const variants = bySize(product.variants);
  const [sku, setSku] = useState(() => (variants.find((v) => v.sku === asked) ?? variants.find((v) => v.stock > 0) ?? variants[0]).sku);
  const [busy, setBusy] = useState(false);
  // The busy button stays enabled, to keep the focus: two presses add once.
  const sending = useRef(false);
  const [moved, setMoved] = useState("");
  const [note, setNote] = useState<{ ok: boolean; message: string }>();
  const chosen = variants.find((v) => v.sku === sku)!;
  const attributes = { ...product.attributes, ...chosen.attributes };

  // The other choice stays where the two are sold together.
  const pick = (name: string, value: string, other: string) => {
    const offered = variants.filter((v) => String(v.attributes[name]) === value && v.stock > 0);
    const next: Variant | undefined = offered.find((v) => v.attributes[other] === chosen.attributes[other]) ?? offered[0];
    const was = chosen.attributes[other];
    const now = next?.attributes[other];
    const changed = other === "color" ? "colour" : "size";
    setMoved(was !== undefined && now !== undefined && was !== now ? `We have no ${value} in ${was}. The ${changed} is now ${now}.` : "");
    if (next) setSku(next.sku);
    setNote(undefined);
  };

  const buy = async () => {
    if (sending.current) return;
    sending.current = true;
    setBusy(true);
    setNote(undefined);
    setNote(await add(sku));
    sending.current = false;
    setBusy(false);
  };

  return (
    <div class="product">
      <figure>
        <Drawing slug={product.slug} name={product.name} attributes={attributes} />
        <figcaption>
          No. {sku}
          {chosen.attributes.color ? `, shown in ${chosen.attributes.color}` : ""}
        </figcaption>
      </figure>
      <div>
        <h1>{product.name}</h1>
        <p>{product.description}</p>
        <p class="price large">{price(product.price_cents)}</p>
        {CHOICES.map(([name, label, other]) => {
          const values = [...new Set(variants.flatMap((v) => (v.attributes[name] === undefined ? [] : [String(v.attributes[name])])))];
          return (
            values.length > 0 && (
              <fieldset class="choice" key={name}>
                <legend>{label}</legend>
                {values.map((value) => {
                  const soldOut = variants.every((v) => String(v.attributes[name]) !== value || v.stock === 0);
                  return (
                    <label key={value}>
                      <input type="radio" name={name} value={value} checked={String(chosen.attributes[name]) === value && !soldOut} disabled={soldOut} onChange={() => pick(name, value, other)} />
                      <span>
                        {value}
                        {soldOut && " sold out"}
                      </span>
                    </label>
                  );
                })}
              </fieldset>
            )
          );
        })}
        <p role="status" class="moved">
          {moved}
        </p>
        {chosen.stock === 0 && <p class="sold-out">Sold out</p>}
        <button type="button" disabled={chosen.stock === 0} aria-disabled={busy || undefined} onClick={buy}>
          {busy ? "Adding…" : "Add to cart"}
        </button>
        <p role="status" class={note && !note.ok ? "note bad" : "note"}>
          {note?.message}
          {note?.ok && (
            <>
              {" "}
              <a href="/cart">Go to cart</a>
            </>
          )}
        </p>
        <table>
          <caption>Specification</caption>
          <tbody>
            <tr>
              <th scope="row">SKU</th>
              <td>{sku}</td>
            </tr>
            {ROWS.map(
              ([name, label]) =>
                attributes[name] !== undefined && (
                  <tr key={name}>
                    <th scope="row">{label}</th>
                    <td>{attributes[name]}</td>
                  </tr>
                ),
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}
