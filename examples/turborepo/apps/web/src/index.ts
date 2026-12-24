import { greeting } from "@example/greeting";

const escapes: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;" };

// [impl:greeting/fr-001#1]
// [impl:escaping/fr-001#1]
export function page(url: string): string {
  const name = new URL(url, "http://localhost").searchParams.get("name") ?? "";
  const text = greeting(name).replace(/[&<>]/g, (character) => escapes[character]);
  return `<!doctype html><title>Greeting</title><h1>${text}</h1>`;
}
