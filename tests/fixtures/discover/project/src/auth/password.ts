// [impl:auth/fr-020#1]
export function checkPassword(account: Account, password: string): boolean {
  return verify(account.passwordHash, password);
}
