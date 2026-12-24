import { expect, test } from "vitest";
import { validateRegistration } from "../src/index";

test("password length", () => {
  const register = (length: number) =>
    validateRegistration({ email: "a@b.c", password: "x".repeat(length) });
  expect(register(7)).toHaveProperty("password");
  expect(register(8)).toEqual({});
});
