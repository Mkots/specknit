# Callback of an identity provider

`GET /auth/callback?code=...` exchanges the code for a verified email address. It answers with a session cookie if there is
an account with this address.
