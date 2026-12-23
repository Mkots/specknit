export function greeting(name: string): string {
  // [impl:greeting/fr-002#1]
  return `Hello, ${name.trim() || "world"}!`;
}
