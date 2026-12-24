export const fields = [
  { name: "email", label: "Your e-mail", type: "email" },
  { name: "password", label: "Pick a password", type: "password" },
  { name: "fax", label: "Fax", type: "tel", disabled: process.env.FAX !== "on" },
];
