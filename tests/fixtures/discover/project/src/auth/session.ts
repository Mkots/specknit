// [impl:auth/fr-001#2]
export function createSession(account: Account): Session {
  return { account: account.id, expires: inDays(30) };
}
