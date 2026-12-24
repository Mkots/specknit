// [impl:registration/fr-001#1]
export function register(email: string, acceptedTerms: boolean): Account {
  if (!acceptedTerms) throw new Error("terms not accepted");
  return createAccount(email);
}
