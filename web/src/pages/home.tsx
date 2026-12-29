import { DEPARTMENTS, useLoad, type List } from "../catalog";
import { useSettled } from "../router";
import { Loading, Message, Plates, title } from "./parts";

export function Home({ shop }: { shop: string }) {
  // Five: a lead plate of two rows and two rows of two beside it.
  const { data, error, retry } = useLoad<List>("products?category=clothing&per_page=5");
  useSettled(Boolean(data || error));
  title(shop);
  return (
    <>
      <h1 class="hidden">{shop}</h1>
      <h2 class="title">From the clothing shelf</h2>
      <p>Knits, shirts and coats, cut plain and made to be worn often.</p>
      {data ? (
        <Plates items={data.items} params={new URLSearchParams()} heading="h3" lead />
      ) : error ? (
        <Message heading="We could not reach our catalog" level="h2" bad>
          <p>Try again in a minute.</p>
          <button type="button" class="secondary" onClick={retry}>
            Try again
          </button>
        </Message>
      ) : (
        <Loading plates={5} />
      )}
      <h2>Departments</h2>
      <ul class="departments">
        {DEPARTMENTS.map(({ slug, name, holds }) => (
          <li key={slug}>
            <a href={`/category/${slug}`}>{name}</a> <span>{holds}</span>
          </li>
        ))}
      </ul>
    </>
  );
}
