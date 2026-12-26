import "fake-indexeddb/auto";
import { expect, test } from "vitest";
import { refused, returnPath } from "./account";
import type { ErrorCode } from "./shop/client";

test.each<[ErrorCode, string | undefined, string]>([
  ["email_taken", "email", "This address already has an account."],
  ["code_invalid", "code", "That code is not right."],
  ["code_expired", "code", "That code has expired."],
  ["attempts_exceeded", "code", "No attempts are left"],
  ["email_not_confirmed", undefined, "Your address is not confirmed yet."],
  ["invalid_credentials", "password", "The address or the password is wrong."],
  ["wrong_proof", undefined, "could not prove who it is"],
  ["no_storage", undefined, "does not let the shop keep your login"],
  ["invalid_request", undefined, "cannot read what is in the form"],
  ["vault_unavailable", undefined, "We could not reach our vault."],
  ["unreachable", undefined, "We could not reach the shop."],
])("%s has its own words", (code, field, words) => {
  expect(refused(code)).toEqual({ field, text: expect.stringContaining(words) });
});

test.each([
  ["", "/account"],
  ["?next=%2Fcheckout", "/checkout"],
  ["?next=%2Fproduct%2Fa%3Fsku%3DB", "/product/a?sku=B"],
  ["?next=https%3A%2F%2Fevil.example%2F", "/account"],
  ["?next=%2F%2Fevil.example", "/account"],
  ["?next=%2F.%2F%2Fevil.example", "/account"],
  ["?next=%5C%5Cevil.example", "/account"],
  ["?next=http%3A%2F%2F%5B", "/account"],
])("after a login %o leads to %s, on this shop only", (query, path) => {
  expect(returnPath(query)).toBe(path);
});
