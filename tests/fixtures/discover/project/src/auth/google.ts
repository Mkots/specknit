export async function googleCallback(code: string): Promise<Session> {
  const email = await exchange(code);
  const account = await findAccount(email);
  if (!account) throw new Error("unknown account");
  return createSession(account);
}
