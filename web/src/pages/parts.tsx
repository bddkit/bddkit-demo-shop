// What more than one page draws.

import type { ComponentChildren } from "preact";
import { price, shownVariant, type Product } from "../catalog";
import { Drawing } from "../drawing";
import { useSettled } from "../router";

export function Message({ heading, level: Heading = "h1", bad, children }: { heading: string; level?: "h1" | "h2"; bad?: boolean; children: ComponentChildren }) {
  return (
    <div class={bad ? "message bad" : "message"}>
      <Heading>{heading}</Heading>
      {children}
    </div>
  );
}

export const SHOP = "bddkit demo shop";

export const title = (text: string) => {
  document.title = text === SHOP ? SHOP : `${text} - ${SHOP}`;
};

export function NotFound({ heading = "Page not found" }: { heading?: string }) {
  useSettled(true);
  title(heading);
  return (
    <Message heading={heading}>
      <p>We have nothing at this address.</p>
      <a href="/">Go to the home page</a>
    </Message>
  );
}

export function Unavailable({ retry }: { retry: () => void }) {
  useSettled(true);
  title("We could not reach our catalog");
  return (
    <Message heading="We could not reach our catalog" bad>
      <p>Nothing you chose is lost. Try again in a minute.</p>
      <p>
        <button type="button" class="secondary" onClick={retry}>
          Try again
        </button>{" "}
        <a href="/">Go to the home page</a>
      </p>
    </Message>
  );
}

/** Ruled empty plates of the final size. */
export function Loading({ plates = 6 }: { plates?: number }) {
  return (
    <div aria-busy="true">
      <p role="status">Loading</p>
      <ul class="grid" aria-hidden="true">
        {Array.from({ length: plates }, () => (
          <li class="plate empty" />
        ))}
      </ul>
    </div>
  );
}

/** `params` are those of the list: they pick the variant that is drawn and named. */
export function Plates({ items, params, heading: Heading, lead }: { items: Product[]; params: URLSearchParams; heading: "h2" | "h3"; lead?: boolean }) {
  return (
    <ul class={lead ? "grid lead" : "grid"}>
      {items.map((product) => {
        const variant = shownVariant(product.variants, params);
        const { author, brand, material } = product.attributes;
        const picked = params.has("q") || [...params.keys()].some((name) => name.startsWith("attr."));
        return (
          <li class="plate" key={product.slug}>
            <Drawing slug={product.slug} name={product.name} attributes={{ ...product.attributes, ...variant.attributes }} />
            <Heading>
              <a href={`/product/${product.slug}${picked ? `?sku=${encodeURIComponent(variant.sku)}` : ""}`}>{product.name}</a>
            </Heading>
            <p class="line">{[author, brand, material].filter(Boolean).join(", ")}</p>
            {variant.stock === 0 && <p class="sold-out">Sold out</p>}
            <p class="foot">
              <span>No. {variant.sku}</span> <span class="price">{price(product.price_cents)}</span>
            </p>
          </li>
        );
      })}
    </ul>
  );
}
