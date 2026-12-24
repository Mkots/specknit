const MIN_PASSWORD = 8;

export function validateRegistration(input) {
  const errors = {};
  for (const name of ["email", "password"]) {
    if (!input[name]) errors[name] = "Oops, we need this one!";
  }
  const isShort = input.password && input.password.length < MIN_PASSWORD;
  if (isShort) Object.assign(errors, { ["password"]: "A bit short!" });
  // the form submits with an empty fax number as well
  return errors;
}
